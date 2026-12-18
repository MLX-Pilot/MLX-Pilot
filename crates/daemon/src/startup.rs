use std::sync::Arc;

use ollama_provider::{OllamaProvider, OllamaRuntimeStatus, RuntimePhase};
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Provider {
    Mlx,
    Llamacpp,
    Ollama,
}

#[derive(Debug, Deserialize)]
pub(super) struct StartupRequest {
    pub provider: Provider,
    #[serde(default)]
    pub install: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProviderStartupStatus {
    pub provider: String,
    pub phase: String,
    pub step: String,
    pub message: String,
    pub ready: bool,
    pub applicable: bool,
    pub error: Option<String>,
    pub executable_path: Option<String>,
    pub version: Option<String>,
    pub pid: Option<u32>,
    pub process_origin: Option<String>,
    pub external_server_detected: Option<bool>,
    pub external_server_version: Option<String>,
    pub external_server_pid: Option<u32>,
    pub gpu_expected: Option<bool>,
    pub gpu_detected: Option<bool>,
    pub gpu_name: Option<String>,
    pub vram_bytes: Option<u64>,
    pub backend: Option<String>,
    pub install_version: Option<String>,
    pub install_size_bytes: Option<u64>,
    pub install_path: Option<String>,
    #[serde(skip)]
    cancellation: Option<CancellationToken>,
}

impl ProviderStartupStatus {
    fn checking(provider: &str, message: &str) -> Self {
        Self {
            provider: provider.to_string(),
            phase: "checking".to_string(),
            step: "checking".to_string(),
            message: message.to_string(),
            ready: false,
            applicable: true,
            error: None,
            executable_path: None,
            version: None,
            pid: None,
            process_origin: None,
            external_server_detected: None,
            external_server_version: None,
            external_server_pid: None,
            gpu_expected: None,
            gpu_detected: None,
            gpu_name: None,
            vram_bytes: None,
            backend: None,
            install_version: None,
            install_size_bytes: None,
            install_path: None,
            cancellation: None,
        }
    }

    fn idle(provider: &str) -> Self {
        let mut status = Self::checking(provider, "Sob demanda");
        status.phase = "idle".into();
        status.step = "idle".into();
        status
    }

    fn ready(provider: &str, message: &str, executable_path: Option<String>) -> Self {
        let mut status = Self::checking(provider, message);
        status.phase = "ready".to_string();
        status.step = "ready".to_string();
        status.ready = true;
        status.executable_path = executable_path;
        status
    }

    fn unavailable(provider: &str, error: String, applicable: bool) -> Self {
        let mut status = Self::checking(
            provider,
            if applicable {
                "Provider indisponivel"
            } else {
                "Nao aplicavel nesta plataforma"
            },
        );
        status.phase = if applicable {
            "failed".to_string()
        } else {
            "unsupported".to_string()
        };
        status.step = status.phase.clone();
        status.applicable = applicable;
        status.error = Some(error);
        status
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct StartupSnapshot {
    pub phase: String,
    pub step: String,
    pub message: String,
    pub progress_percent: Option<f64>,
    pub bytes_downloaded: u64,
    pub bytes_total: Option<u64>,
    pub bytes_per_second: Option<u64>,
    pub can_cancel: bool,
    pub app_ready: bool,
    pub ready: bool,
    pub degraded: bool,
    pub operation_id: Option<String>,
    pub providers: Vec<ProviderStartupStatus>,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct StartupCoordinator {
    mlx: Arc<RwLock<ProviderStartupStatus>>,
    llamacpp: Arc<RwLock<ProviderStartupStatus>>,
}

impl Default for StartupCoordinator {
    fn default() -> Self {
        Self {
            mlx: Arc::new(RwLock::new(ProviderStartupStatus::idle("mlx"))),
            llamacpp: Arc::new(RwLock::new(ProviderStartupStatus::idle("llamacpp"))),
        }
    }
}

impl StartupCoordinator {
    pub(super) async fn start(&self, state: &crate::AppState, request: StartupRequest) {
        match request.provider {
            Provider::Ollama => state.ollama_provider.connect_runtime(request.install).await,
            Provider::Mlx => {
                let mlx = state.mlx_provider.clone();
                Self::prepare(self.mlx.clone(), "mlx", async move {
                    mlx.prepare_runtime().await
                })
                .await;
            }
            Provider::Llamacpp => {
                let llama = state.llamacpp_provider.clone();
                Self::prepare(self.llamacpp.clone(), "llamacpp", async move {
                    llama.prepare_runtime().await
                })
                .await;
            }
        }
    }

    async fn prepare(
        slot: Arc<RwLock<ProviderStartupStatus>>,
        id: &'static str,
        operation: impl std::future::Future<Output = Result<String, mlx_ollama_core::ProviderError>>
            + Send
            + 'static,
    ) {
        let cancellation = CancellationToken::new();
        {
            let mut status = slot.write().await;
            if status.cancellation.is_some() {
                return;
            }
            *status = ProviderStartupStatus::checking(id, "Verificando o motor");
            status.cancellation = Some(cancellation.clone());
        }
        tokio::spawn(async move {
            let next = tokio::select! {
                biased;
                _ = cancellation.cancelled() => {
                    let mut stopped = ProviderStartupStatus::idle(id);
                    stopped.phase = "cancelled".into();
                    stopped.step = "cancelled".into();
                    stopped.message = "Operacao cancelada".into();
                    stopped
                }
                result = operation => match result {
                    Ok(path) => ProviderStartupStatus::ready(id, "Motor pronto", Some(path)),
                    Err(error) => ProviderStartupStatus::unavailable(id, error.to_string(),
                        id != "mlx" || cfg!(all(target_os = "macos", target_arch = "aarch64"))),
                }
            };
            *slot.write().await = next;
        });
    }

    pub(super) async fn cancel(&self, provider: Provider, ollama: &OllamaProvider) {
        let slot = match provider {
            Provider::Ollama => return ollama.cancel_runtime_operation(),
            Provider::Mlx => &self.mlx,
            Provider::Llamacpp => &self.llamacpp,
        };
        if let Some(token) = &slot.read().await.cancellation {
            token.cancel();
        }
    }

    pub(super) async fn record_mlx_inference(&self, provider: &mlx_provider::MlxProvider) {
        if provider.native_ready() {
            let mut mlx = self.mlx.write().await;
            if !mlx.ready && mlx.cancellation.is_none() {
                *mlx = ProviderStartupStatus::ready(
                    "mlx",
                    "MLX pronto",
                    Some(provider.config().command.clone()),
                );
            }
        }
    }

    pub(super) async fn record_llama_binary(&self, path: String) {
        let mut llama = self.llamacpp.write().await;
        if !llama.ready && llama.cancellation.is_none() {
            *llama = ProviderStartupStatus::ready("llamacpp", "llama.cpp pronto", Some(path));
        }
    }

    pub async fn snapshot(&self, ollama: &OllamaProvider, strata_ready: bool) -> StartupSnapshot {
        let ollama_status = ollama.runtime_status().await;
        let mlx = self.mlx.read().await.clone();
        let llamacpp = self.llamacpp.read().await.clone();
        let ollama_view = ollama_provider_view(&ollama_status);
        let mut providers = vec![ollama_view, llamacpp, mlx];
        if strata_ready {
            providers.push(ProviderStartupStatus::ready(
                "strata",
                "Strata is serving on loopback",
                None,
            ));
        }
        let ready = providers.iter().any(|p| p.ready);
        let degraded = ready
            && providers
                .iter()
                .filter(|p| p.ready)
                .all(|p| p.phase == "degraded");
        let active = providers.iter().find(|p| {
            matches!(
                p.phase.as_str(),
                "checking" | "downloading" | "installing" | "updating" | "starting" | "validating"
            )
        });
        let summary = active
            .or_else(|| providers.iter().find(|p| p.ready && p.phase == "ready"))
            .or_else(|| providers.iter().find(|p| p.phase != "idle"))
            .unwrap_or(&providers[0]);
        StartupSnapshot {
            phase: summary.phase.clone(),
            step: summary.step.clone(),
            message: summary.message.clone(),
            progress_percent: ollama_status.progress_percent,
            bytes_downloaded: ollama_status.bytes_downloaded,
            bytes_total: ollama_status.bytes_total,
            bytes_per_second: ollama_status.bytes_per_second,
            can_cancel: ollama_status.can_cancel
                || providers.iter().any(|p| p.cancellation.is_some()),
            app_ready: true,
            ready,
            degraded,
            operation_id: ollama_status.operation_id,
            error: summary.error.clone(),
            providers,
        }
    }
}

fn ollama_status_phase(status: &OllamaRuntimeStatus) -> String {
    match status.phase {
        RuntimePhase::Idle => "idle",
        RuntimePhase::InstallRequired => "install_required",
        RuntimePhase::Checking => "checking",
        RuntimePhase::Downloading => "downloading",
        RuntimePhase::Installing => "installing",
        RuntimePhase::Updating => "updating",
        RuntimePhase::Starting => "starting",
        RuntimePhase::Validating => "validating",
        RuntimePhase::Ready => "ready",
        RuntimePhase::Degraded => "degraded",
        RuntimePhase::Failed => "failed",
        RuntimePhase::Cancelled => "cancelled",
    }
    .to_string()
}

fn ollama_provider_view(status: &OllamaRuntimeStatus) -> ProviderStartupStatus {
    ProviderStartupStatus {
        provider: "ollama".to_string(),
        phase: ollama_status_phase(status),
        step: status.step.clone(),
        message: status.message.clone(),
        ready: status.provider_ready,
        applicable: true,
        error: status.error.clone(),
        executable_path: status.executable_path.clone(),
        version: status.installed_version.clone(),
        pid: status.pid,
        process_origin: Some(status.process_origin.clone()),
        external_server_detected: Some(status.external_server_detected),
        external_server_version: status.external_server_version.clone(),
        external_server_pid: status.external_server_pid,
        gpu_expected: Some(status.gpu.expected),
        gpu_detected: status.gpu.backend.as_ref().map(|_| status.gpu.detected),
        gpu_name: status.gpu.name.clone(),
        vram_bytes: status.gpu.vram_bytes,
        backend: status.gpu.backend.clone(),
        install_version: status
            .install_path
            .as_ref()
            .map(|_| status.required_version.clone()),
        install_size_bytes: status.install_size_bytes,
        install_path: status.install_path.clone(),
        cancellation: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ollama_provider::OllamaProviderConfig;

    #[tokio::test]
    async fn only_native_mlx_success_marks_startup_and_health_ready() {
        let startup = StartupCoordinator::default();
        let ollama = OllamaProvider::new(OllamaProviderConfig::default());
        let mlx = mlx_provider::MlxProvider::new(Default::default());
        mlx.record_inference_success(true);
        startup.record_mlx_inference(&mlx).await;
        assert!(!startup.snapshot(&ollama, false).await.ready);
        mlx.clone().record_inference_success(false);
        startup.record_mlx_inference(&mlx).await;
        let status = startup.snapshot(&ollama, false).await;
        assert!(status.ready);
        assert!(crate::health_body(crate::LocalProviderMode::Mlx, &status).provider_ready);
        assert!(status
            .providers
            .iter()
            .filter(|p| p.provider != "mlx")
            .all(|p| p.phase == "idle"));
    }

    #[tokio::test]
    async fn an_available_engine_opens_the_app_while_other_runtimes_prepare() {
        let startup = StartupCoordinator::default();
        *startup.llamacpp.write().await = ProviderStartupStatus::ready(
            "llamacpp",
            "llama.cpp pronto",
            Some("llama-server".into()),
        );
        let ollama = OllamaProvider::new(OllamaProviderConfig::default());
        let status = startup.snapshot(&ollama, false).await;
        assert!(status.app_ready);
        assert!(!status.degraded);
        assert_eq!(status.providers.iter().filter(|p| p.ready).count(), 1);
        assert_eq!(status.phase, "ready");
        assert_eq!(status.providers[0].gpu_detected, None);
    }

    #[tokio::test]
    async fn targeted_preparation_coalesces_duplicates_and_cancels_only_the_target() {
        let startup = StartupCoordinator::default();
        let ollama = OllamaProvider::new(OllamaProviderConfig::default());
        StartupCoordinator::prepare(startup.llamacpp.clone(), "llamacpp", std::future::pending())
            .await;
        StartupCoordinator::prepare(startup.llamacpp.clone(), "llamacpp", async {
            panic!("duplicate prepare")
        })
        .await;
        StartupCoordinator::prepare(startup.mlx.clone(), "mlx", std::future::pending()).await;
        startup.cancel(Provider::Llamacpp, &ollama).await;
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            while startup.llamacpp.read().await.phase != "cancelled" {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert_eq!(startup.mlx.read().await.phase, "checking");
        assert_eq!(ollama.runtime_status().await.phase, RuntimePhase::Idle);
        startup.cancel(Provider::Mlx, &ollama).await;
    }

    #[test]
    fn startup_requires_a_target_and_explicit_consent() {
        for bad in [r#"{}"#, r#"{"provider":"all"}"#, r#"{"install":true}"#] {
            assert!(serde_json::from_str::<StartupRequest>(bad).is_err());
        }
        let req: StartupRequest = serde_json::from_str(r#"{"provider":"ollama"}"#).unwrap();
        assert!(!req.install);
    }

    #[tokio::test]
    async fn idle_app_is_ready_without_claiming_inference_is_ready() {
        let startup = StartupCoordinator::default();
        let ollama = OllamaProvider::new(OllamaProviderConfig::default());
        let status = startup.snapshot(&ollama, false).await;
        assert!(status.app_ready);
        assert!(!status.ready);
        assert_eq!(status.phase, "idle");
        assert!(status.providers.iter().all(|p| p.phase == "idle"));
        assert!(status.operation_id.is_none());
        assert!(!status.can_cancel);
        assert!(!status.providers.iter().any(|p| p.ready));
        assert!(!status.degraded);
    }

    #[tokio::test]
    async fn healthy_strata_does_not_inherit_optional_backend_failures() {
        let startup = StartupCoordinator::default();
        *startup.llamacpp.write().await =
            ProviderStartupStatus::unavailable("llamacpp", "not installed".into(), true);
        let ollama = OllamaProvider::new(OllamaProviderConfig::default());
        let status = startup.snapshot(&ollama, true).await;
        assert_eq!(status.phase, "ready");
        assert!(!status.degraded);
        assert!(status
            .providers
            .iter()
            .any(|p| p.provider == "llamacpp" && p.phase == "failed"));
    }
}
