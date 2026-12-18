use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use futures_util::StreamExt;
use reqwest::Url;
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio::sync::RwLock;

const HF_SOURCE_ID: &str = "huggingface";

#[derive(Debug, Clone)]
pub struct CatalogConfig {
    pub hf_api_base: String,
    pub hf_token: Option<String>,
    pub downloads_root: PathBuf,
    pub search_limit_default: usize,
    pub download_timeout: Duration,
}

impl CatalogConfig {
    pub fn source_download_dir(&self, source: CatalogSource) -> PathBuf {
        match source {
            CatalogSource::HuggingFace => self.downloads_root.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogSource {
    HuggingFace,
}

impl CatalogSource {
    pub fn parse(value: Option<&str>) -> Result<Self, CatalogError> {
        match value
            .unwrap_or(HF_SOURCE_ID)
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            HF_SOURCE_ID => Ok(Self::HuggingFace),
            other => Err(CatalogError::BadRequest(format!(
                "source '{other}' nao suportada. Use: {HF_SOURCE_ID}"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            CatalogSource::HuggingFace => HF_SOURCE_ID,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CatalogService {
    http: reqwest::Client,
    cfg: CatalogConfig,
    jobs: Arc<RwLock<HashMap<String, DownloadJob>>>,
    cancel_flags: Arc<RwLock<HashMap<String, Arc<AtomicBool>>>>,
    sequence: Arc<AtomicU64>,
}

impl CatalogService {
    pub fn new(cfg: CatalogConfig) -> Result<Self, CatalogError> {
        let http = reqwest::Client::builder()
            .user_agent("mlx-ollama-pilot/0.1")
            .timeout(Duration::from_secs(40))
            .build()
            .map_err(|error| CatalogError::Unavailable(format!("http client: {error}")))?;

        Ok(Self {
            http,
            cfg,
            jobs: Arc::new(RwLock::new(HashMap::new())),
            cancel_flags: Arc::new(RwLock::new(HashMap::new())),
            sequence: Arc::new(AtomicU64::new(1)),
        })
    }

    pub(crate) fn downloads_root(&self) -> &Path {
        &self.cfg.downloads_root
    }

    pub fn list_sources(&self) -> Vec<CatalogSourceDescriptor> {
        vec![CatalogSourceDescriptor {
            id: HF_SOURCE_ID.to_string(),
            name: "Hugging Face".to_string(),
            kind: "model-hub".to_string(),
            supports_download: true,
            description: "Catalogo publico de modelos com download direto para a pasta local."
                .to_string(),
        }]
    }

    pub async fn search_models(
        &self,
        query: CatalogSearchQuery,
    ) -> Result<Vec<RemoteModelCard>, CatalogError> {
        let source = CatalogSource::parse(query.source.as_deref())?;
        let limit = query
            .limit
            .unwrap_or(self.cfg.search_limit_default)
            .clamp(1, 40);

        match source {
            CatalogSource::HuggingFace => {
                self.search_huggingface(query.query.as_deref(), limit).await
            }
        }
    }

    async fn search_huggingface(
        &self,
        query: Option<&str>,
        limit: usize,
    ) -> Result<Vec<RemoteModelCard>, CatalogError> {
        let base = self.cfg.hf_api_base.trim_end_matches('/');
        let mut url = Url::parse(&format!("{base}/api/models"))
            .map_err(|error| CatalogError::Unavailable(format!("HF api url invalida: {error}")))?;

        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("limit", &limit.to_string());
            pairs.append_pair("sort", "downloads");
            pairs.append_pair("direction", "-1");
            pairs.append_pair("full", "true");
            if let Some(value) = query.map(str::trim).filter(|v| !v.is_empty()) {
                pairs.append_pair("search", value);
            }
        }

        let models = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|error| CatalogError::Network(format!("falha na busca HF: {error}")))?
            .error_for_status()
            .map_err(|error| CatalogError::Network(format!("resposta invalida HF: {error}")))?
            .json::<Vec<HfModelSearchItem>>()
            .await
            .map_err(|error| CatalogError::Network(format!("json invalido HF: {error}")))?;

        let mut cards = Vec::with_capacity(models.len());

        for model in models {
            let size_bytes = self.fetch_hf_model_size_bytes(&model.id).await.ok();
            cards.push(to_remote_card(model, size_bytes));
        }

        Ok(cards)
    }

    async fn fetch_hf_model_size_bytes(&self, model_id: &str) -> Result<u64, CatalogError> {
        let detail = self.fetch_hf_model_detail(model_id).await?;
        let size = detail
            .siblings
            .iter()
            .filter_map(|entry| entry.size)
            .sum::<u64>();

        if size == 0 {
            return Err(CatalogError::Unavailable(
                "nao foi possivel estimar tamanho do repositorio".to_string(),
            ));
        }

        Ok(size)
    }

    async fn fetch_hf_model_detail(&self, model_id: &str) -> Result<HfModelDetail, CatalogError> {
        let encoded_id = encode_repo_id(model_id);
        let base = self.cfg.hf_api_base.trim_end_matches('/');
        let url = format!("{base}/api/models/{encoded_id}?blobs=true");

        let mut request = self.http.get(url);
        if let Some(token) = self
            .cfg
            .hf_token
            .as_ref()
            .filter(|value| !value.trim().is_empty())
        {
            request = request.bearer_auth(token);
        }

        request
            .send()
            .await
            .map_err(|error| CatalogError::Network(format!("falha ao detalhar modelo: {error}")))?
            .error_for_status()
            .map_err(|error| CatalogError::Network(format!("erro em detalhe de modelo: {error}")))?
            .json::<HfModelDetail>()
            .await
            .map_err(|error| CatalogError::Network(format!("json invalido em detalhe: {error}")))
    }

    pub async fn create_download(
        &self,
        request: CreateDownloadRequest,
    ) -> Result<DownloadJob, CatalogError> {
        let source = CatalogSource::parse(Some(&request.source))?;

        let model_id = request.model_id.trim();
        if model_id.is_empty() {
            return Err(CatalogError::BadRequest(
                "model_id nao pode ser vazio".to_string(),
            ));
        }

        let destination = self.cfg.source_download_dir(source).join(format!(
            "{}--{}",
            source.as_str(),
            sanitize_model_id(model_id)
        ));

        if let Some(parent) = destination.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|source| CatalogError::Io {
                    context: format!("criando pasta {}", parent.display()),
                    source,
                })?;
        }

        let job_id = self.generate_job_id();
        let created_at = now_epoch_ms();

        let job = DownloadJob {
            id: job_id.clone(),
            source: source.as_str().to_string(),
            model_id: model_id.to_string(),
            destination: destination.display().to_string(),
            revision: None,
            status: DownloadStatus::Queued,
            created_at,
            started_at: None,
            finished_at: None,
            output: None,
            error: None,
            allow_patterns: request.allow_patterns,
            progress_percent: 0.0,
            bytes_downloaded: 0,
            bytes_total: 0,
            total_files: 0,
            completed_files: 0,
            current_file: None,
            can_cancel: true,
        };

        let cancel_flag = Arc::new(AtomicBool::new(false));
        {
            let mut jobs = self.jobs.write().await;
            let mut flags = self.cancel_flags.write().await;
            flags.insert(job_id.clone(), cancel_flag.clone());
            jobs.insert(job_id.clone(), job.clone());
        }

        let service = self.clone();
        tokio::spawn(async move {
            service.execute_download(job_id, cancel_flag).await;
        });

        Ok(job)
    }

    pub async fn cancel_download(&self, job_id: &str) -> Result<DownloadJob, CatalogError> {
        let mut jobs = self.jobs.write().await;
        let job = jobs
            .get_mut(job_id)
            .ok_or_else(|| CatalogError::NotFound(format!("download '{job_id}' nao encontrado")))?;
        if !job.can_cancel {
            return Err(CatalogError::BadRequest(
                "download nao pode mais ser cancelado".to_string(),
            ));
        }
        let flags = self.cancel_flags.read().await;
        let flag = flags
            .get(job_id)
            .ok_or_else(|| CatalogError::BadRequest("download nao esta ativo".to_string()))?;
        flag.store(true, Ordering::Relaxed);
        job.status = DownloadStatus::Cancelling;
        job.output = Some("cancelamento solicitado".to_string());
        job.can_cancel = false;
        Ok(job.clone())
    }

    pub async fn list_downloads(&self) -> Vec<DownloadJob> {
        let jobs = self.jobs.read().await;
        let mut ordered = jobs.values().cloned().collect::<Vec<_>>();
        ordered.sort_by_key(|b| std::cmp::Reverse(b.created_at));
        ordered
    }

    pub async fn get_download(&self, job_id: &str) -> Option<DownloadJob> {
        let jobs = self.jobs.read().await;
        jobs.get(job_id).cloned()
    }

    async fn execute_download(&self, job_id: String, cancel_flag: Arc<AtomicBool>) {
        self.patch_job(&job_id, |job| {
            if job.can_cancel {
                job.status = DownloadStatus::Running;
                job.started_at = Some(now_epoch_ms());
                job.error = None;
                job.output = Some("download em andamento".to_string());
            }
        })
        .await;

        let snapshot = match self.get_download(&job_id).await {
            Some(value) => value,
            None => return,
        };

        let source = match CatalogSource::parse(Some(&snapshot.source)) {
            Ok(value) => value,
            Err(error) => {
                self.fail_job(&job_id, error.to_string()).await;
                return;
            }
        };

        let destination = PathBuf::from(&snapshot.destination);
        let started = Instant::now();

        let result = match source {
            CatalogSource::HuggingFace => {
                self.run_hf_download(
                    &job_id,
                    &snapshot.model_id,
                    &destination,
                    &snapshot.allow_patterns,
                    cancel_flag.clone(),
                )
                .await
            }
        };

        match result {
            Ok(output) => {
                self.patch_job(&job_id, |job| {
                    job.status = DownloadStatus::Completed;
                    job.finished_at = Some(now_epoch_ms());
                    job.output = Some(format!("{output} ({}s)", started.elapsed().as_secs()));
                    job.error = None;
                    job.progress_percent = 100.0;
                    job.can_cancel = false;
                    job.current_file = None;
                })
                .await;
            }
            Err(CatalogError::Cancelled { details }) => {
                self.patch_job(&job_id, |job| {
                    job.status = DownloadStatus::Cancelled;
                    job.finished_at = Some(now_epoch_ms());
                    job.output = Some("download cancelado".to_string());
                    job.error = Some(details);
                    job.can_cancel = false;
                    job.current_file = None;
                })
                .await;
            }
            Err(error) => {
                self.fail_job(&job_id, error.to_string()).await;
            }
        }

        let mut flags = self.cancel_flags.write().await;
        flags.remove(&job_id);
    }

    async fn run_hf_download(
        &self,
        job_id: &str,
        model_id: &str,
        destination: &Path,
        allow_patterns: &[String],
        cancel_flag: Arc<AtomicBool>,
    ) -> Result<String, CatalogError> {
        check_cancelled(&cancel_flag)?;
        let detail = self.fetch_hf_model_detail(model_id).await?;
        let revision = detail.revision()?;
        let root = self.cfg.source_download_dir(CatalogSource::HuggingFace);
        let staging = tempfile::Builder::new()
            .prefix(".download-")
            .tempdir_in(root)
            .map_err(|source| CatalogError::Io {
                context: "criando pasta temporaria para o download".into(),
                source,
            })?;

        let mut files = detail
            .siblings
            .iter()
            .filter(|entry| should_include_file(&entry.rfilename, allow_patterns))
            .collect::<Vec<_>>();

        files.retain(|entry| !entry.rfilename.trim().is_empty());

        if files.is_empty() {
            return Err(CatalogError::BadRequest(
                "nenhum arquivo para baixar com os filtros informados".to_string(),
            ));
        }

        let total_files = files.len();
        let bytes_total = files.iter().filter_map(|entry| entry.size).sum::<u64>();

        self.patch_job(job_id, |job| {
            job.revision = Some(revision.to_string());
            job.total_files = total_files;
            job.bytes_total = bytes_total;
            job.progress_percent = 0.0;
            job.completed_files = 0;
            job.bytes_downloaded = 0;
        })
        .await;

        let base = self.cfg.hf_api_base.trim_end_matches('/');

        let mut downloaded_bytes = 0_u64;
        let mut completed_files = 0_usize;

        for file in files {
            check_cancelled(&cancel_flag)?;

            self.patch_job(job_id, |job| {
                job.current_file = Some(file.rfilename.clone());
            })
            .await;

            let file_relative = safe_hf_file(&file.rfilename)?;
            let target_file = staging.path().join(&file_relative);
            if let Some(parent) = target_file.parent() {
                tokio::fs::create_dir_all(parent)
                    .await
                    .map_err(|source| CatalogError::Io {
                        context: format!("criando pasta {}", parent.display()),
                        source,
                    })?;
            }

            let mut request = self
                .http
                .get(format!(
                    "{base}/{}/resolve/{revision}/{}?download=1",
                    encode_repo_id(model_id),
                    encode_file_path(&file_relative)
                ))
                .timeout(self.cfg.download_timeout);

            if let Some(token) = self
                .cfg
                .hf_token
                .as_ref()
                .filter(|value| !value.trim().is_empty())
            {
                request = request.bearer_auth(token);
            }

            let response = request
                .send()
                .await
                .map_err(|error| {
                    CatalogError::Network(format!("falha ao baixar arquivo: {error}"))
                })?
                .error_for_status()
                .map_err(|error| {
                    CatalogError::Network(format!("erro no download de arquivo: {error}"))
                })?;

            let mut stream = response.bytes_stream();
            let mut writer = tokio::fs::File::create_new(&target_file)
                .await
                .map_err(|source| CatalogError::Io {
                    context: format!("criando arquivo temporario {}", target_file.display()),
                    source,
                })?;

            let mut last_update = Instant::now();
            let before_file = downloaded_bytes;

            while let Some(next) = stream.next().await {
                check_cancelled(&cancel_flag)?;

                let chunk = next.map_err(|error| {
                    CatalogError::Network(format!("falha no stream do arquivo: {error}"))
                })?;

                writer
                    .write_all(&chunk)
                    .await
                    .map_err(|source| CatalogError::Io {
                        context: format!("escrevendo arquivo {}", target_file.display()),
                        source,
                    })?;

                downloaded_bytes = downloaded_bytes.saturating_add(chunk.len() as u64);

                if last_update.elapsed() >= Duration::from_millis(140) {
                    let bytes_total_copy = bytes_total;
                    let current_file_copy = file_relative.clone();
                    self.patch_job(job_id, |job| {
                        job.bytes_downloaded = downloaded_bytes;
                        job.progress_percent = calc_progress_percent(
                            downloaded_bytes,
                            bytes_total_copy,
                            completed_files,
                            total_files,
                        );
                        job.current_file = Some(current_file_copy);
                    })
                    .await;
                    last_update = Instant::now();
                }
            }

            if file
                .size
                .is_some_and(|size| size != downloaded_bytes - before_file)
            {
                return Err(CatalogError::Network(format!(
                    "tamanho incorreto no download de {file_relative}"
                )));
            }
            writer.flush().await.map_err(|source| CatalogError::Io {
                context: format!("flush arquivo {}", target_file.display()),
                source,
            })?;

            completed_files = completed_files.saturating_add(1);
            let bytes_total_copy = bytes_total;
            self.patch_job(job_id, |job| {
                job.completed_files = completed_files;
                job.bytes_downloaded = downloaded_bytes;
                job.progress_percent = calc_progress_percent(
                    downloaded_bytes,
                    bytes_total_copy,
                    completed_files,
                    total_files,
                );
            })
            .await;
        }

        let mut jobs = self.jobs.write().await;
        check_cancelled(&cancel_flag)?;
        // Publish one complete revision without merging with older, filtered downloads.
        let destination = if destination.symlink_metadata().is_ok() {
            let name = destination
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            destination.with_file_name(format!("{name}--{}--{job_id}", &revision[..12]))
        } else {
            destination.to_owned()
        };
        tokio::fs::rename(staging.path(), &destination)
            .await
            .map_err(|source| CatalogError::Io {
                context: format!("publicando download em {}", destination.display()),
                source,
            })?;
        if let Some(job) = jobs.get_mut(job_id) {
            job.destination = destination.display().to_string();
            job.can_cancel = false;
        }
        Ok(format!("download concluido em {}", destination.display()))
    }

    async fn fail_job(&self, job_id: &str, error: String) {
        self.patch_job(job_id, |job| {
            job.status = DownloadStatus::Failed;
            job.finished_at = Some(now_epoch_ms());
            job.error = Some(error);
            job.can_cancel = false;
            job.current_file = None;
        })
        .await;
    }

    async fn patch_job<F>(&self, job_id: &str, patch: F)
    where
        F: FnOnce(&mut DownloadJob),
    {
        let mut jobs = self.jobs.write().await;
        if let Some(job) = jobs.get_mut(job_id) {
            patch(job);
        }
    }

    fn generate_job_id(&self) -> String {
        let sequence = self.sequence.fetch_add(1, Ordering::Relaxed);
        format!("dl-{}-{sequence}", now_epoch_ms())
    }
}

#[derive(Debug, Serialize)]
pub struct CatalogSourceDescriptor {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub supports_download: bool,
    pub description: String,
}

#[derive(Debug, Deserialize)]
pub struct CatalogSearchQuery {
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RemoteModelCard {
    pub source: String,
    pub model_id: String,
    pub name: String,
    pub author: String,
    pub task: Option<String>,
    pub downloads: u64,
    pub likes: u64,
    pub size_bytes: Option<u64>,
    pub last_modified: Option<String>,
    pub tags: Vec<String>,
    pub summary: Option<String>,
    pub model_url: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateDownloadRequest {
    pub source: String,
    pub model_id: String,
    #[serde(default)]
    pub allow_patterns: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadJob {
    pub id: String,
    pub source: String,
    pub model_id: String,
    pub destination: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    pub status: DownloadStatus,
    pub created_at: u128,
    pub started_at: Option<u128>,
    pub finished_at: Option<u128>,
    pub output: Option<String>,
    pub error: Option<String>,
    pub allow_patterns: Vec<String>,
    pub progress_percent: f32,
    pub bytes_downloaded: u64,
    pub bytes_total: u64,
    pub total_files: usize,
    pub completed_files: usize,
    pub current_file: Option<String>,
    pub can_cancel: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadStatus {
    Queued,
    Running,
    Cancelling,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug)]
pub enum CatalogError {
    BadRequest(String),
    NotFound(String),
    Network(String),
    Cancelled {
        details: String,
    },
    Io {
        context: String,
        source: std::io::Error,
    },
    Unavailable(String),
}

impl std::fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CatalogError::BadRequest(message) => write!(formatter, "{message}"),
            CatalogError::NotFound(message) => write!(formatter, "{message}"),
            CatalogError::Network(message) => write!(formatter, "{message}"),
            CatalogError::Cancelled { details } => write!(formatter, "{details}"),
            CatalogError::Io { context, source } => write!(formatter, "{context}: {source}"),
            CatalogError::Unavailable(message) => write!(formatter, "{message}"),
        }
    }
}

impl std::error::Error for CatalogError {}

#[derive(Debug, Deserialize)]
struct HfModelSearchItem {
    id: String,
    #[serde(default)]
    pipeline_tag: Option<String>,
    #[serde(default)]
    downloads: Option<u64>,
    #[serde(default)]
    likes: Option<u64>,
    #[serde(default, rename = "lastModified")]
    last_modified: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default, rename = "cardData")]
    card_data: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct HfModelDetail {
    sha: Option<String>,
    #[serde(default)]
    siblings: Vec<HfSibling>,
}

impl HfModelDetail {
    fn revision(&self) -> Result<&str, CatalogError> {
        self.sha
            .as_deref()
            .filter(|sha| sha.len() == 40 && sha.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .ok_or_else(|| {
                CatalogError::Unavailable("revisao invalida no catalogo Hugging Face".into())
            })
    }
}

fn safe_hf_file(name: &str) -> Result<String, CatalogError> {
    let path = name.replace('\\', "/");
    if path
        .split('/')
        .any(|part| part.is_empty() || part.ends_with(['.', ' ']) || part.contains(':'))
        || !Path::new(&path)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
    {
        return Err(CatalogError::BadRequest(
            "caminho invalido no catalogo Hugging Face".into(),
        ));
    }
    Ok(path)
}

fn check_cancelled(flag: &AtomicBool) -> Result<(), CatalogError> {
    if flag.load(Ordering::Relaxed) {
        return Err(CatalogError::Cancelled {
            details: "cancelado pelo usuario".into(),
        });
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
struct HfSibling {
    #[serde(default)]
    rfilename: String,
    #[serde(default)]
    size: Option<u64>,
}

fn to_remote_card(model: HfModelSearchItem, size_bytes: Option<u64>) -> RemoteModelCard {
    let author = model
        .id
        .split('/')
        .next()
        .map(ToString::to_string)
        .unwrap_or_else(|| "unknown".to_string());

    let name = model
        .id
        .split('/')
        .nth(1)
        .map(ToString::to_string)
        .unwrap_or_else(|| model.id.clone());

    let summary = model
        .card_data
        .as_ref()
        .and_then(|value| value.get("description"))
        .and_then(serde_json::Value::as_str)
        .map(ToString::to_string);

    RemoteModelCard {
        source: HF_SOURCE_ID.to_string(),
        model_id: model.id.clone(),
        name,
        author,
        task: model.pipeline_tag,
        downloads: model.downloads.unwrap_or(0),
        likes: model.likes.unwrap_or(0),
        size_bytes,
        last_modified: model.last_modified,
        tags: model.tags,
        summary,
        model_url: format!("https://huggingface.co/{}", model.id),
    }
}

fn sanitize_model_id(model_id: &str) -> String {
    let sanitized = model_id
        .chars()
        .map(|character| match character {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' | '.' => character,
            _ => '-',
        })
        .collect::<String>()
        .trim_matches('-')
        .to_string();

    if sanitized.is_empty() {
        "model".to_string()
    } else {
        sanitized
    }
}

fn encode_repo_id(repo_id: &str) -> String {
    repo_id
        .split('/')
        .map(|segment| urlencoding::encode(segment).into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn encode_file_path(path: &str) -> String {
    path.split('/')
        .map(|segment| urlencoding::encode(segment).into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn now_epoch_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

fn calc_progress_percent(
    bytes_downloaded: u64,
    bytes_total: u64,
    completed_files: usize,
    total_files: usize,
) -> f32 {
    if bytes_total > 0 {
        ((bytes_downloaded as f64 / bytes_total as f64) * 100.0).clamp(0.0, 100.0) as f32
    } else if total_files > 0 {
        ((completed_files as f64 / total_files as f64) * 100.0).clamp(0.0, 100.0) as f32
    } else {
        0.0
    }
}

fn should_include_file(file: &str, patterns: &[String]) -> bool {
    if patterns.is_empty() {
        return true;
    }

    patterns
        .iter()
        .any(|pattern| wildcard_match(pattern.trim(), file))
}

fn wildcard_match(pattern: &str, value: &str) -> bool {
    if pattern.is_empty() {
        return false;
    }

    wildcard_match_impl(
        &pattern.chars().collect::<Vec<_>>(),
        0,
        &value.chars().collect::<Vec<_>>(),
        0,
    )
}

fn wildcard_match_impl(pattern: &[char], p_idx: usize, value: &[char], v_idx: usize) -> bool {
    if p_idx == pattern.len() {
        return v_idx == value.len();
    }

    match pattern[p_idx] {
        '*' => {
            if wildcard_match_impl(pattern, p_idx + 1, value, v_idx) {
                return true;
            }

            let mut index = v_idx;
            while index < value.len() {
                if wildcard_match_impl(pattern, p_idx + 1, value, index + 1) {
                    return true;
                }
                index += 1;
            }

            false
        }
        '?' => {
            if v_idx < value.len() {
                wildcard_match_impl(pattern, p_idx + 1, value, v_idx + 1)
            } else {
                false
            }
        }
        expected => {
            if v_idx < value.len() && expected == value[v_idx] {
                wildcard_match_impl(pattern, p_idx + 1, value, v_idx + 1)
            } else {
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_service() -> CatalogService {
        CatalogService::new(CatalogConfig {
            hf_api_base: "http://127.0.0.1:9".to_string(),
            hf_token: None,
            downloads_root: std::env::temp_dir().join("mlx-pilot-catalog-tests"),
            search_limit_default: 10,
            download_timeout: Duration::from_secs(1),
        })
        .expect("catalog service")
    }

    #[tokio::test]
    async fn hf_download_pins_revision_and_preserves_existing_snapshot() {
        const SHA: &str = "a123456789012345678901234567890123456789";
        let root = tempfile::tempdir().unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let application = axum::Router::new()
            .route(
                "/api/models/acme/model",
                axum::routing::get(|| async {
                    axum::Json(serde_json::json!({
                        "sha": SHA,
                        "siblings": [
                            {"rfilename":"tokenizer/chat_template.jinja", "size":3},
                            {"rfilename":"unused.gguf"}
                        ]
                    }))
                }),
            )
            .route(
                &format!("/acme/model/resolve/{SHA}/tokenizer/chat_template.jinja"),
                axum::routing::get(|| async { "new" }),
            );
        let server = tokio::spawn(async move { axum::serve(listener, application).await.unwrap() });
        let service = CatalogService::new(CatalogConfig {
            hf_api_base: format!("http://{address}"),
            downloads_root: root.path().to_owned(),
            ..test_service().cfg
        })
        .unwrap();
        let old = root
            .path()
            .join(format!("huggingface--{}", sanitize_model_id("acme/model")));
        std::fs::create_dir(&old).unwrap();
        std::fs::write(old.join("old.gguf"), "keep").unwrap();
        let job = service
            .create_download(CreateDownloadRequest {
                source: "huggingface".into(),
                model_id: "acme/model".into(),
                allow_patterns: vec!["tokenizer/*".into()],
            })
            .await
            .unwrap();
        let completed = tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                let job = service.get_download(&job.id).await.unwrap();
                if !job.can_cancel {
                    let terminal = matches!(
                        job.status,
                        DownloadStatus::Completed | DownloadStatus::Failed
                    );
                    if terminal {
                        break job;
                    }
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
        server.abort();
        assert_eq!(
            completed.status,
            DownloadStatus::Completed,
            "{:?}",
            completed.error
        );
        assert_eq!(completed.revision.as_deref(), Some(SHA));
        let dest = PathBuf::from(completed.destination);
        assert_ne!(dest, old);
        assert_eq!(
            std::fs::read_to_string(old.join("old.gguf")).unwrap(),
            "keep"
        );
        assert_eq!(
            std::fs::read_to_string(dest.join("tokenizer/chat_template.jinja")).unwrap(),
            "new"
        );
        assert!(!dest.join("unused.gguf").exists());
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 2);
    }

    #[test]
    fn invalid_hub_metadata_cannot_escape_staging_or_use_main() {
        for path in [
            "../model.gguf",
            "a/.. /model.gguf",
            "C:/model.gguf",
            "//model.gguf",
        ] {
            assert!(safe_hf_file(path).is_err());
        }
        for payload in [r#"{}"#, r#"{"sha":"main"}"#, r#"{"sha":"../main"}"#] {
            let detail: HfModelDetail = serde_json::from_str(payload).unwrap();
            assert!(detail.revision().is_err());
        }
    }

    #[tokio::test]
    async fn cancelling_job_disables_repeated_cancellation() {
        let service = test_service();
        let job_id = "dl-test-cancel".to_string();
        let flag = Arc::new(AtomicBool::new(false));

        service.jobs.write().await.insert(
            job_id.clone(),
            DownloadJob {
                id: job_id.clone(),
                source: HF_SOURCE_ID.to_string(),
                model_id: "acme/model".to_string(),
                destination: "unused".to_string(),
                revision: None,
                status: DownloadStatus::Running,
                created_at: 1,
                started_at: Some(1),
                finished_at: None,
                output: None,
                error: None,
                allow_patterns: Vec::new(),
                progress_percent: 42.0,
                bytes_downloaded: 42,
                bytes_total: 100,
                total_files: 1,
                completed_files: 0,
                current_file: Some("model.gguf".to_string()),
                can_cancel: true,
            },
        );
        service
            .cancel_flags
            .write()
            .await
            .insert(job_id.clone(), flag.clone());

        let cancelled = service
            .cancel_download(&job_id)
            .await
            .expect("cancel request");

        assert_eq!(cancelled.status, DownloadStatus::Cancelling);
        assert!(!cancelled.can_cancel);
        assert!(flag.load(Ordering::Relaxed));
        assert!(matches!(
            service.cancel_download(&job_id).await,
            Err(CatalogError::BadRequest(_))
        ));
    }

    #[test]
    fn progress_prefers_known_byte_total() {
        assert_eq!(calc_progress_percent(50, 100, 0, 4), 50.0);
        assert_eq!(calc_progress_percent(0, 0, 2, 4), 50.0);
    }
}
