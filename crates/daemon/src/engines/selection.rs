//! Resolve only the explicitly approved overlay. There is no compiler on the inference path.
use super::*;
use crate::strata_runtime::Drafting;

pub(super) fn policy(strata: &Path) -> Result<String> {
    let path = strata.join("drafting-overrides.json");
    let bytes = if path.try_exists()? {
        ensure!(
            path.canonicalize()?.starts_with(strata.canonicalize()?)
                && path.metadata()?.len() <= 1024 * 1024,
            "Invalid drafting settings"
        );
        fs::read(path)?
    } else {
        Vec::new()
    };
    Ok(compiler::hash(&serde_json::to_vec(&(
        compiler::hash(&bytes),
        std::env::var("STRATA_PCIE_FAST_LINK").as_deref() == Ok("1"),
    ))?))
}

pub(crate) struct Selection {
    pub launch: Arc<Launch>,
    pub id: String,
    pub drafting: Drafting,
    executor: Executor,
    root: PathBuf,
}

impl Selection {
    pub fn loaded(&self, log: &Path, fingerprint: Option<&str>) -> bool {
        let Ok(bytes) = fs::read(log) else {
            return false;
        };
        let content = String::from_utf8_lossy(&bytes);
        let threads = match &self.executor {
            Executor::Official { runtime } => {
                return self.launch.profile.as_ref().is_some_and(|profile| {
                    runtime.loaded(profile, &content, fingerprint)
                        && runtime.within_limits(&inventory::usage(0))
                });
            }
            Executor::Cuda { threads, .. } => threads,
        };
        let marker = format!("[mlx-engine] loaded sm=120 threads={} audit=0", threads);
        content
            .lines()
            .any(|line| line.trim_end().ends_with(&marker))
            && content.lines().any(|line| {
                line.contains("engine started:")
                    && line.contains("engine-kit")
                    && line.contains("--kv int8")
            })
    }

    pub fn quarantine(&self) {
        if let Err(error) = store::quarantine(&self.root, &self.id) {
            tracing::warn!(%error, "Failed to quarantine inactive accelerator");
        }
    }
}

pub(crate) async fn selected(
    strata: &Path,
    path: &Path,
    context: u32,
    token: &CancellationToken,
) -> Result<Option<Selection>> {
    let Some(service) = LOCAL.get().filter(|s| s.provider.runtime.root == strata) else {
        return Ok(None);
    };
    if !path
        .file_name()
        .is_some_and(|f| f.eq_ignore_ascii_case(inventory::Q3_FILE))
        || !service.root.join("engines.sqlite").is_file()
    {
        return Ok(None);
    }
    for base in [
        &service.provider.models_dir,
        &service.provider.downloads_dir,
    ] {
        let Ok(root) = base.canonicalize() else {
            continue;
        };
        let Ok(relative) = path.strip_prefix(root) else {
            continue;
        };
        let model = format!("strata::{}", relative.to_string_lossy());
        let (_, Some(id), _) = store::binding(&service.root, &model)? else {
            continue;
        };
        let manifest = store::load(&service.root, &id, &model)?;
        if manifest.context != context {
            return Ok(None);
        }
        ensure!(service.model(&model)? == path, "Modelo ativo mudou");
        let launch = validate(strata, path, &manifest, token.clone()).await?;
        return Ok(Some(Selection {
            launch: Arc::new(launch),
            id,
            drafting: manifest.drafting,
            executor: manifest.executor,
            root: service.root.clone(),
        }));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn passive_when_unbound() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("strata");
        let token = CancellationToken::new();
        assert!(
            selected(&root, &dir.path().join(inventory::Q3_FILE), 4096, &token)
                .await?
                .is_none()
        );
        assert!(!root_for(&root).exists());
        Ok(())
    }

    #[test]
    fn startup_requires_both_executor_and_selected_kernel() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().to_owned();
        let log = root.join("trial.log");
        let selected = Selection {
            root: root.clone(),
            id: "candidate".into(),
            executor: Executor::Cuda {
                threads: 128,
                digest: String::new(),
                compiler: compiler::compiler_key(),
            },
            drafting: Drafting::Mtp,
            launch: Arc::new(Launch {
                profile: None,
                executable: None,
                module: None,
                audit: false,
                benchmark: false,
            }),
        };
        let lines="engine started: engine-kit/strata.exe --kv int8\n[mlx-engine] loaded sm=120 threads=128 audit=0";
        for bad in [
            lines.replace("engine-kit", "other"),
            lines.replace("128", "256"),
            lines.replace("audit=0", "audit=1"),
        ] {
            fs::write(&log, bad)?;
            assert!(!selected.loaded(&log, None));
        }
        fs::write(&log, lines)?;
        assert!(selected.loaded(&log, None));
        let before = policy(&root)?;
        fs::write(root.join("drafting-overrides.json"), "{}")?;
        assert_ne!(before, policy(&root)?);
        store::record(&root, "candidate", "test", "recommended", &json!({}))?;
        selected.quarantine();
        assert_eq!(store::history(&root)?[0]["state"], "quarantined");
        assert!(store::switch(&root, "test", 0, Some("candidate"), false).is_err());
        Ok(())
    }
}
