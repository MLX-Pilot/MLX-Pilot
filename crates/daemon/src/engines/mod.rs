//! Explicit local-only builds. No HTTP endpoints for building, signing or applying code.
mod campaign;
mod drafting;
pub(crate) use drafting::calibrated;
#[cfg(all(test, windows))]
mod lifecycle_tests;
mod selection;
mod store;
mod trial;
mod tuning;
pub(crate) use selection::{selected, Selection};

use crate::{
    jobs::{JobCtx, JobRegistry, JobStatus},
    strata::StrataProvider,
};
use anyhow::{anyhow, bail, ensure, Context, Result};
use mlx_engine_builder::{
    bench::{self, Sample, Suite},
    compiler, inventory,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Profile {
    prefill: String,
    reserve: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tuning: Option<tuning::Tuning>,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(untagged)]
enum Executor {
    Cuda {
        compiler: String,
        digest: String,
        threads: u32,
    },
    Official {
        runtime: tuning::Approval,
    },
}
#[derive(Serialize, Deserialize, Clone)]
struct Manifest {
    model: String,
    device: String,
    content: String,
    #[serde(flatten)]
    executor: Executor,
    profile_hash: String,
    policy: String,
    drafting: crate::strata_runtime::Drafting,
    profile: Option<Profile>,
    run: String,
    context: u32,
}

pub(crate) struct Launch {
    profile: Option<Profile>,
    executable: Option<PathBuf>,
    module: Option<(PathBuf, fs::File)>,
    audit: bool,
    benchmark: bool,
}
impl Launch {
    pub(crate) fn configure(&self, cfg: &mut Value) -> Result<()> {
        if let Some(p) = self.profile.as_ref().filter(|p| p.tuning.is_none()) {
            *cfg = bench::profile_with(cfg, &p.prefill, p.reserve)?;
        }
        if let Some(path) = &self.executable {
            cfg["exe"] = json!(path);
        }
        Ok(())
    }
    pub(crate) fn prepare_session(&self, cfg: &mut Value) -> Result<()> {
        // Apply only after drafting selection. Control interprets user_args as manual overrides.
        if let Some(p) = &self.profile {
            if let Some(t) = &p.tuning {
                t.configure(p, cfg)?;
            }
        }
        if self.benchmark {
            bench::disable_parking(cfg)?;
        }
        Ok(())
    }
    pub(crate) fn environment(&self, cmd: &mut tokio::process::Command) {
        if let Some((path, _)) = &self.module {
            cmd.env("MLX_PILOT_CUBIN", crate::strata_runtime::engine_path(path))
                .env("MLX_PILOT_AUDIT", if self.audit { "1" } else { "0" });
        }
    }
}

fn root_for(strata: &Path) -> PathBuf {
    strata.with_file_name("engines")
}

fn profile_path(strata: &Path, model: &Path, ctx: u32) -> PathBuf {
    let id = compiler::hash(model.as_os_str().as_encoded_bytes());
    strata
        .join("profiles")
        .join(format!("{id}-{ctx}"))
        .join("strata-qwen4-35b-a3b-gsq-rco-q3_k.json")
}
fn current_profile(strata: &Path, model: &Path, ctx: u32) -> Result<(Value, String)> {
    let path = profile_path(strata, model, ctx);
    if !path.exists() {
        return Ok((json!({}), compiler::hash(b"")));
    }
    ensure!(
        path.metadata()?.len() < 512 * 1024
            && path.canonicalize()?.starts_with(strata.canonicalize()?),
        "Invalid Strata profile"
    );
    let bytes = fs::read(path)?;
    Ok((serde_json::from_slice(&bytes)?, compiler::hash(&bytes)))
}

fn weights(strata: &Path, model: &Path) -> Result<Vec<PathBuf>> {
    fn include(dir: &Path, paths: &mut Vec<PathBuf>, depth: u8) -> Result<()> {
        ensure!(
            depth < 5 && dir.is_dir() && !dir.is_symlink(),
            "Invalid prepared model"
        );
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            ensure!(
                paths.len() < 1000 && !entry.file_type()?.is_symlink(),
                "Invalid prepared model files"
            );
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                include(&path, paths, depth + 1)?;
            } else if entry.file_type()?.is_file() {
                paths.push(path);
            }
        }
        Ok(())
    }
    let mut paths = vec![model.to_owned(), model.with_file_name(inventory::PLE_FILE)];
    include(
        &strata.join("data/models/qwen4-35b-a3b/prepared/GSQ-RCO-Q3_K"),
        &mut paths,
        0,
    )?;
    include(
        &strata.join("data/packs/qwen4-35b-a3b-gsq-rco-q3_k"),
        &mut paths,
        0,
    )?;
    // Invalidate the approval when Control, the pinned feed or baseline executor changes.
    let release = crate::strata_runtime::RELEASE;
    let control = strata.join(format!("control-{release}"));
    let engine = strata.join(format!(
        "components-{release}/shapes/q4_lite/engine/{}-windows-x86_64-cuda-cuda13",
        crate::strata_runtime::CUDA13_ENGINE
    ));
    for dir in [&control, &engine] {
        ensure!(
            dir.is_dir(),
            "Instale o Strata CUDA 13 e prepare o Q3_K antes de construir."
        );
    }
    paths.extend([
        control.join(".verified-sha256"),
        control.join("strata.py"),
        strata.join(format!("feed-{release}/strata-feed.json")),
        engine.join("strata.exe"),
        engine.join("engine-component.json"),
    ]);
    paths[2..].sort();
    let root = strata.canonicalize()?;
    for p in &paths[2..] {
        ensure!(
            p.canonicalize()?.starts_with(&root),
            "Unconfined model input"
        );
    }
    Ok(paths)
}

async fn identity(strata: &Path, model: &Path, token: CancellationToken) -> Result<String> {
    let paths = weights(strata, model)?;
    tokio::task::spawn_blocking(move || inventory::integrity(&paths, &token))
        .await?
        .map_err(anyhow::Error::msg)
}

fn check_hardware(hw: &inventory::Hardware) -> Result<&str> {
    ensure!(
        hw.compute_capability.as_deref() == Some("12.0"),
        "Este kit requer CUDA sm_120."
    );
    hw.device_key
        .as_deref()
        .context("Identificação da GPU indisponível")
}

#[derive(Deserialize, Clone, Debug, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Build {
    pub model: String,
    pub minutes: u32,
    pub suite: Suite,
    #[serde(default)]
    pub min_ram_mib: Option<u64>,
    #[serde(default)]
    pub max_vram_mib: Option<u64>,
}
#[derive(Deserialize, Debug)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Inventory,
    OmlxPlan {
        options: mlx_engine_builder::omlx_memory::Preview,
    },
    Preview {
        model: String,
        suite: Option<Suite>,
    },
    Build {
        spec: Build,
    },
    Status,
    Cancel {
        id: String,
    },
    Apply {
        model: String,
        revision: i64,
        id: String,
    },
    Restore {
        model: String,
        revision: i64,
    },
    Reset {
        model: String,
        revision: i64,
    },
    SetDrafting {
        model: String,
        id: Option<String>,
        revision: i64,
    },
}

struct Active {
    id: String,
    committed: bool,
}

pub(crate) struct Service {
    provider: Arc<StrataProvider>,
    jobs: Arc<JobRegistry>,
    active: Mutex<Option<Active>>,
    root: PathBuf,
}

static LOCAL: OnceLock<Arc<Service>> = OnceLock::new();
pub(crate) fn register(provider: Arc<StrataProvider>) {
    let _ = LOCAL.set(Service::new(provider));
}
pub async fn command(req: Request) -> Result<Value, String> {
    let service = LOCAL
        .get()
        .ok_or_else(|| "O daemon local ainda não está pronto.".to_string())?;
    service.action(req).await.map_err(|e| format!("{e:#}"))
}

impl Service {
    pub(crate) fn new(provider: Arc<StrataProvider>) -> Arc<Self> {
        let root = root_for(&provider.runtime.root);
        Arc::new(Self {
            root,
            provider,
            jobs: Arc::new(JobRegistry::new(1)),
            active: Mutex::new(None),
        })
    }

    fn model(&self, id: &str) -> Result<PathBuf> {
        ensure!(
            id.starts_with("strata::"),
            "Selecione um modelo Strata do catálogo."
        );
        let path = self.provider.artifact(id)?;
        ensure!(
            [&self.provider.models_dir, &self.provider.downloads_dir]
                .iter()
                .any(|base| {
                    base.canonicalize()
                        .ok()
                        .and_then(|dir| path.strip_prefix(dir).ok())
                        .is_some_and(|relative| {
                            relative.as_os_str() == std::ffi::OsStr::new(&id["strata::".len()..])
                        })
                }),
            "Identificador diferente do catálogo."
        );
        ensure!(
            path.file_name()
                .is_some_and(|s| s.eq_ignore_ascii_case(inventory::Q3_FILE)),
            "É necessário o Qwen4 GSQ-RCO Q3_K preparado."
        );
        Ok(path)
    }

    async fn preview(&self, id: &str, suite: Option<Suite>) -> Result<Value> {
        let context = if matches!(suite, Some(Suite::Extended | Suite::Drafting)) {
            8192
        } else {
            4096
        };
        let path = self.model(id)?;
        let hw = inventory::hardware().await.map_err(anyhow::Error::msg)?;
        let info = inventory::inspect(&path).map_err(anyhow::Error::msg)?;
        let (p, hash) = current_profile(&self.provider.runtime.root, &path, context)?;
        let (revision, active, previous) = store::binding(&self.root, id)?;
        let (draft_revision, draft_active) = drafting::binding(&self.root, id)?;
        let draft = suite == Some(Suite::Drafting);
        let runtime = suite == Some(Suite::Runtime);
        let available = (|| -> Result<_> {
            if draft {
                drafting::preflight(&self.provider.runtime.root, &hw, &p, &path)?;
                return Ok(None);
            }
            ensure!(
                (!runtime && context != 8192) || draft_active.is_none(),
                "Remova a preferência de drafting antes de comparar estes motores."
            );
            check_hardware(&hw)?;
            if runtime {
                tuning::preflight(&self.provider.runtime.root, &hw, &p, &path)?;
            } else {
                compiler::kit_path()?;
            }
            weights(&self.provider.runtime.root, &path)?;
            inventory::plan(&hw, &info, context, 1024, 1024)
                .map(Some)
                .map_err(anyhow::Error::msg)
        })();
        Ok(
            json!({"model":id,"info":info,"hardware":hw,"memory":available.as_ref().ok(),
            "blocked":available.err().map(|e|e.to_string()),"profile_hash":hash,
            "reference":{"drafting":p["drafting"],"args":p["user_args"],"context":context,"parallel":1},
            "runtime_profile":runtime,"drafting":draft,"draft_revision":draft_revision,"draft_active":draft_active,
            "revision":revision,"active":active,"previous":previous}),
        )
    }

    pub(crate) async fn action(self: &Arc<Self>, req: Request) -> Result<Value> {
        match req {
            Request::OmlxPlan { options } => crate::omlx::preview::memory(options).await,
            Request::Inventory => {
                let hw = inventory::hardware().await.map_err(anyhow::Error::msg)?;
                let mut models = vec![];
                for dir in [&self.provider.models_dir, &self.provider.downloads_dir] {
                    let base = dir.clone();
                    let entries = tokio::task::spawn_blocking(move || {
                        llamacpp_provider::discover_model_files(&base, "gguf")
                    })
                    .await?
                    .unwrap_or_default();
                    for p in entries {
                        if let Ok(id) = p.strip_prefix(dir) {
                            let id = format!("strata::{}", id.to_string_lossy());
                            if !models.iter().any(|m: &Value| m["id"] == id) {
                                let compatible = self.model(&id).is_ok();
                                models.push(json!({"id":id,"compatible":compatible,"name":p.file_name().unwrap_or_default().to_string_lossy()}));
                            }
                        }
                    }
                }
                for entry in self.provider.local_entries().await {
                    if !models.iter().any(|m| m["id"] == entry.id) {
                        models.push(json!({"name":entry.name,"compatible":self.model(&entry.id).is_ok(),"id":entry.id}));
                    }
                }
                let mut status = serde_json::to_value(self.provider.runtime.status().await)?;
                status.as_object_mut().unwrap().remove("base_url");
                Ok(
                    json!({"omlx_preview":cfg!(all(target_os="macos",target_arch="aarch64")), "hardware":hw,"models":models,"runtime":status,"history":store::history(&self.root)?,"kit":compiler::kit_path().is_ok()}),
                )
            }
            Request::Preview { model, suite } => self.preview(&model, suite).await,
            Request::Status => {
                let active = self.active.lock().await.as_ref().map(|a| a.id.clone());
                if let Some(id) = active {
                    if let Some(job) = self.jobs.get(&id).await {
                        let mut result = serde_json::to_value(&job)?;
                        result["progress"] = self.last_event(&id);
                        return Ok(result);
                    }
                }
                Ok(Value::Null)
            }
            Request::Cancel { id } => {
                let active = self.active.lock().await;
                ensure!(
                    active
                        .as_ref()
                        .is_some_and(|job| job.id == id && !job.committed),
                    "Trabalho desconhecido ou já encerrado"
                );
                ensure!(
                    self.jobs.cancel(&id).await.is_some(),
                    "Trabalho já encerrado"
                );
                Ok(json!({"cancelling":true}))
            }
            Request::Build { spec } => {
                ensure!(
                    (512..=262144).contains(&spec.min_ram_mib.unwrap_or(1024))
                        && spec
                            .max_vram_mib
                            .is_none_or(|v| (4096..=262144).contains(&v)),
                    "Limites de memória inválidos."
                );
                ensure!(
                    (5..=360).contains(&spec.minutes),
                    "Escolha um limite entre 5 e 360 minutos."
                );
                self.model(&spec.model)?;
                if !matches!(spec.suite, Suite::Drafting | Suite::Runtime) {
                    compiler::kit_path()?;
                }
                let mut active = self.active.lock().await;
                if let Some(prev) = active.as_ref() {
                    if self
                        .jobs
                        .get(&prev.id)
                        .await
                        .is_some_and(|j| matches!(j.status, JobStatus::Queued | JobStatus::Running))
                    {
                        return Ok(json!({"id":prev.id,"running":true}));
                    }
                }
                let guard = self.provider.runtime.reserve().await?;
                let file_lock = store::lock(&self.root)?;
                if matches!(spec.suite, Suite::Extended | Suite::Runtime) {
                    ensure!(
                        drafting::binding(&self.root, &spec.model)?.1.is_none(),
                        "Remova a preferência de drafting antes de comparar estes motores."
                    );
                }
                let this = self.clone();
                let id = self
                    .jobs
                    .spawn("engine-build", move |ctx| async move {
                        let _locks = (guard, file_lock);
                        let result = this.execute(&spec, &ctx).await;
                        result.map_err(|e| format!("{e:#}"))
                    })
                    .await;
                *active = Some(Active {
                    id: id.clone(),
                    committed: false,
                });
                Ok(json!({"id":id}))
            }
            Request::Apply {
                model,
                revision,
                id,
            } => self.change(&model, revision, Some(id), false).await,
            Request::Restore { model, revision } => {
                self.change(&model, revision, None, false).await
            }
            Request::Reset { model, revision } => self.change(&model, revision, None, true).await,
            Request::SetDrafting {
                model,
                id,
                revision,
            } => self.set_drafting(&model, id.as_deref(), revision).await,
        }
    }
    async fn change(
        &self,
        model: &str,
        revision: i64,
        id: Option<String>,
        reset: bool,
    ) -> Result<Value> {
        let _guard = self.provider.runtime.reserve().await?;
        let _file_lock = store::lock(&self.root)?;
        let (rev, old, prev) = store::binding(&self.root, model)?;
        let restore = id.is_none();
        ensure!(
            revision == rev && (!restore || old.is_some()),
            "Revisão de motor inválida."
        );
        let next = if restore && !reset { prev } else { id };
        if let Some(run) = &next {
            ensure!(
                drafting::binding(&self.root, model)?.1.is_none(),
                "Remova a preferência de drafting antes de aplicar o motor."
            );
            let path = self.model(model)?;
            let manifest = store::load(&self.root, run, model)?;
            validate(
                &self.provider.runtime.root,
                &path,
                &manifest,
                CancellationToken::new(),
            )
            .await?;
        }
        store::switch(&self.root, model, rev, next.as_deref(), restore)?;
        Ok(json!({"revision":rev+1,"active":next}))
    }
    fn run_dir(&self, id: &str) -> PathBuf {
        self.root.join("runs").join(id)
    }
    fn last_event(&self, id: &str) -> Value {
        let dir = self.run_dir(id);
        let mut value = fs::read(dir.join("progress.json"))
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or(Value::Null);
        if let Ok(text) = fs::read_to_string(dir.join("events.ndjson")) {
            let log: Vec<Value> = text
                .lines()
                .rev()
                .take(12)
                .filter_map(|line| serde_json::from_str(line).ok())
                .collect();
            value["recent"] = json!(log);
        }
        value
    }
}

async fn validate(
    strata: &Path,
    path: &Path,
    m: &Manifest,
    token: CancellationToken,
) -> Result<Launch> {
    let hardware = inventory::hardware().await.map_err(anyhow::Error::msg)?;
    ensure!(
        check_hardware(&hardware)? == m.device
            && selection::policy(strata)? == m.policy
            && current_profile(strata, path, m.context)?.1 == m.profile_hash,
        "Perfil ou hardware mudou."
    );
    let info = inventory::inspect(path).map_err(anyhow::Error::msg)?;
    let (prefill, reserve) = m
        .profile
        .as_ref()
        .map(|p| (p.prefill.parse().unwrap_or_default(), p.reserve))
        .unwrap_or((1024, 1024));
    let plan = inventory::plan(&hardware, &info, m.context, prefill, reserve)
        .map_err(anyhow::Error::msg)?;
    let (executable, module) = match &m.executor {
        Executor::Official { runtime } => {
            runtime.validate(m, &plan)?;
            (None, None)
        }
        Executor::Cuda { digest, .. } => {
            let kit = tokio::task::spawn_blocking(compiler::verify_kit).await??;
            (
                Some(kit.join("strata.exe")),
                Some(store::open_module(&root_for(strata), digest)?),
            )
        }
    };
    ensure!(
        identity(strata, path, token).await? == m.content,
        "Pesos ou auxiliares alterados"
    );
    Ok(Launch {
        profile: m.profile.clone(),
        executable,
        module,
        audit: false,
        benchmark: false,
    })
}

pub fn worker_entry() -> Option<Result<()>> {
    let mut args = std::env::args_os().skip(1);
    if args.next()?.to_str()? != "--mlx-compile-cuda" {
        return None;
    }
    Some((|| {
        let threads = args
            .next()
            .and_then(|v| v.to_str()?.parse().ok())
            .context("Invalid worker request")?;
        ensure!(args.next().is_none(), "Too many parameters");
        let bytes = compiler::compile(threads)?;
        std::io::Write::write_all(&mut std::io::stdout().lock(), &bytes)?;
        Ok(())
    })())
}

/// Laboratory client uses exactly the desktop's build service, without a WebView or Node.
pub async fn laboratory(data: &Path, request: Request) -> Result<Value> {
    let data = crate::strata_runtime::engine_path(data);
    let service = Service::new(Arc::new(StrataProvider::new(
        data.join("strata"),
        data.join("models"),
        data.join("downloads"),
    )?));
    let wait = matches!(request, Request::Build { .. });
    let start = service.action(request).await?;
    if !wait {
        return Ok(start);
    }
    eprintln!("{start}");
    let mut previous = Value::Null;
    loop {
        let state = service.action(Request::Status).await?;
        if state["progress"] != previous {
            previous = state["progress"].clone();
            eprintln!(
                "{} {} {}",
                previous["phase"], previous["message"], previous["details"]["sample"]["decode"]
            );
        }
        if !matches!(state["status"].as_str(), Some("running" | "queued")) {
            ensure!(state["status"] == "done", "{state}");
            return Ok(state);
        }
        tokio::select! {
            _=tokio::signal::ctrl_c()=>{service.action(Request::Cancel{id:start["id"].as_str().unwrap().into()}).await?;}
            _=tokio::time::sleep(Duration::from_secs(1))=>{}
        }
    }
}
