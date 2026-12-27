use super::*;
use axum::{
    body::Body,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use std::io::Write;
use tokio_stream::{wrappers::ReceiverStream, StreamExt};

#[derive(Serialize, Default, Clone, Debug)]
pub(super) struct Trace {
    loaded: bool,
    threads: Option<u64>,
    audit: Option<u64>,
    reports: usize,
    #[serde(skip)]
    invalid: bool,
    pub down: u64,
    pub audited: u64,
    pub mismatches: u64,
    pub resident_gib: Option<f64>,
    pub full_arena: bool,
    pub adaptive_fetch: bool,
    pub cache_slots: Option<u64>,
    file_reads: Option<u64>,
    file_mb: f64,
    pub hit_rate: Option<f64>,
}
fn number(s: &str, marker: &str) -> Option<u64> {
    s.split_once(marker)?
        .1
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

impl Trace {
    pub(super) fn read(text: &str) -> Self {
        let mut trace = Self::default();
        let mut hits = Vec::new();
        for line in text.lines() {
            if line.contains("[mlx-engine] loaded ") {
                trace.invalid |= trace.loaded || number(line, "sm=") != Some(120);
                trace.loaded = true;
                trace.threads = number(line, "threads=");
                trace.audit = number(line, "audit=");
            }
            if line.contains("[mlx-engine] down=") {
                let previous = trace.down;
                trace.reports += 1;
                trace.down = number(line, "down=").unwrap_or_default();
                trace.audited = number(line, "audited=").unwrap_or(u64::MAX);
                trace.mismatches = number(line, "mismatches=").unwrap_or(u64::MAX);
                let expected = if trace.audit == Some(1) {
                    trace.down.checked_mul(2048)
                } else {
                    Some(0)
                };
                // Counters are cumulative. Each DONE, including those after warmup, must advance.
                trace.invalid |= !trace.loaded
                    || trace.down <= previous
                    || trace.mismatches != 0
                    || expected != Some(trace.audited);
            }
            if let Some((_, tail)) = line.split_once("resident RAM mode: ") {
                trace.resident_gib = tail.split_whitespace().next().and_then(|s| s.parse().ok());
                trace.cache_slots = number(tail, "), ");
            }
            if line.contains("strata generate: expert arena: cudaHostRegister")
                && line.contains(" ok")
            {
                trace.full_arena = true;
            }
            if line.contains("strata generate: expert cache ") && line.contains(" slots, ") {
                trace.cache_slots = number(line, "expert cache ").or(trace.cache_slots);
            }
            if line.contains("ADAPT_FETCH is on")
                || line.contains("strata serve: STRATA_ADAPT_FETCH=")
            {
                trace.adaptive_fetch = true;
            }
            // The SM defaults banner precedes the final decision about the resident RAM tier.
            if line.contains("STRATA_ADAPT_FETCH")
                && (line.contains("is not used") || line.contains("is off"))
            {
                trace.adaptive_fetch = false;
            }
            // DONE can omit prefill I/O. Keep the cumulative expert-tier evidence.
            let reads = if line.contains("since the start RAM ") {
                // GGUF mmap reports bytes even when no individual blob was counted.
                if let Some((head, _)) = line.split_once(" MB read") {
                    if let Some(mb) = head
                        .split_whitespace()
                        .last()
                        .and_then(|s| s.parse::<f64>().ok())
                        .filter(|n| n.is_finite())
                    {
                        trace.file_mb = trace.file_mb.max(mb);
                    }
                }
                number(line, ", files ")
            } else {
                line.split_once(" blob reads from the file")
                    .and_then(|(head, _)| head.split_whitespace().last()?.parse().ok())
            };
            trace.file_reads = trace.file_reads.max(reads);
            if let Some((_, tail)) = line.split_once("decode expert cache hit rate: ") {
                if let Ok(p) = tail.split('%').next().unwrap_or_default().parse::<f64>() {
                    hits.push(p);
                }
            }
        }
        if !hits.is_empty() {
            trace.hit_rate = Some(hits.iter().sum::<f64>() / hits.len() as f64);
        }
        trace
    }

    pub(super) fn used_file_tier(&self) -> bool {
        self.file_mb > 0. || self.file_reads.is_some_and(|count| count > 0)
    }
    fn check(&self, mode: &Mode, requests: usize) -> Result<()> {
        if let Some(module) = &mode.module {
            ensure!(
                self.loaded
                    && self.threads == Some(u64::from(module.threads))
                    && self.audit == Some(u64::from(mode.audit)),
                "O módulo carregado difere do plano."
            );
            ensure!(
                !self.invalid && requests > 1 && self.reports == requests,
                "Falha de execução ou validação numérica do módulo de {} threads.",
                module.threads
            );
        } else {
            ensure!(
                !self.loaded && self.reports == 0,
                "Módulo inesperado no controle"
            );
        }
        Ok(())
    }
}

#[derive(Serialize, Clone, Debug)]
pub(super) struct Module {
    pub threads: u32,
    pub digest: String,
    pub compile_ms: u64,
    pub bytes: usize,
    pub reused: bool,
}
#[derive(Serialize, Clone, Debug, Default)]
pub(super) struct Mode {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drafting: Option<crate::strata_runtime::Drafting>,
    pub profile: Option<Profile>,
    pub variant: bool,
    pub module: Option<Module>,
    pub audit: bool,
}

#[derive(Serialize, Default)]
pub(super) struct Peaks {
    pub rss_mib: u64,
    pub vram_mib: Option<u64>,
    pub min_free_mib: Option<u64>,
}

impl Peaks {
    fn observe(&mut self, m: &inventory::Usage, spec: &Build) -> Result<()> {
        self.rss_mib = self.rss_mib.max(m.rss_mib);
        self.vram_mib = self.vram_mib.max(m.vram_mib);
        self.min_free_mib = Some(self.min_free_mib.unwrap_or(u64::MAX).min(m.available_mib));
        ensure!(
            m.available_mib >= spec.min_ram_mib.unwrap_or(1024),
            "Limite de RAM livre atingido"
        );
        if let Some(max) = spec.max_vram_mib {
            ensure!(
                m.vram_mib.context("Telemetria de VRAM indisponível")? <= max,
                "Limite de VRAM atingido"
            );
        }
        Ok(())
    }

    async fn sample(&mut self, pid: u32, spec: &Build) -> Result<inventory::Usage> {
        let usage = tokio::task::spawn_blocking(move || inventory::usage(pid)).await?;
        self.observe(&usage, spec)?;
        Ok(usage)
    }

    async fn monitor(&mut self, pid: u32, spec: &Build) -> Result<()> {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            self.sample(pid, spec).await?;
        }
    }
}

fn check_mtp(tokens: u64, drafts: Option<u64>, accepted: Option<u64>) -> Result<()> {
    ensure!(
        tokens < 64 || matches!((drafts, accepted), (Some(n), Some(a)) if n > 0 && a <= n),
        "Sem propostas MTP válidas"
    );
    Ok(())
}

#[derive(Serialize)]
pub(super) struct Trial {
    pub name: String,
    pub mode: Mode,
    pub startup_ms: u64,
    pub samples: Vec<Sample>,
    pub memory: Peaks,
    pub trace: Trace,
    pub actual: Value,
}

impl Trial {
    pub fn summary(&self) -> Value {
        json!({"name":self.name,"mode":self.mode,"startup_ms":self.startup_ms,
            "memory":self.memory,"trace":self.trace,"first_request":self.samples.first(),"groups":bench::summarize(&self.samples),
            "actual":self.actual})
    }
}

pub(super) struct Run<'a> {
    pub service: &'a Service,
    pub spec: &'a Build,
    pub ctx: &'a JobCtx,
    pub dir: PathBuf,
    pub started: Instant,
    pub context: u32,
    pub token: CancellationToken,
}
impl Run<'_> {
    pub fn event(&self, percent: u8, phase: &str, message: &str, details: Value) -> Result<()> {
        ensure!(
            !self.token.is_cancelled(),
            "Construção cancelada ou limite de tempo atingido"
        );
        self.ctx.progress(percent, phase, message);
        let value = json!({"percent":percent,"phase":phase,"message":message,
            "elapsed":self.started.elapsed().as_secs(),"details":details});
        let mut out = tempfile::NamedTempFile::new_in(&self.dir)?;
        serde_json::to_writer(&mut out, &value)?;
        out.persist(self.dir.join("progress.json"))?;
        let mut events = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(self.dir.join("events.ndjson"))?;
        writeln!(events, "{value}")?;
        Ok(())
    }
    pub async fn trial(&self, name: &str, mode: Mode, suite: Suite, pct: u8) -> Result<Trial> {
        self.event(pct, name, "Carregando modelo", json!(mode))?;
        let prod = &self.service.provider;
        let mut test = StrataProvider::new(
            prod.runtime.root.clone(),
            prod.models_dir.clone(),
            prod.downloads_dir.clone(),
        )?;
        let module = mode
            .module
            .as_ref()
            .map(|m| store::open_module(&self.service.root, &m.digest))
            .transpose()?;
        let executable = if mode.variant {
            Some(compiler::kit_path()?.join("strata.exe"))
        } else {
            None
        };
        test.runtime.experiment = Some(Arc::new(Launch {
            profile: mode.profile.clone(),
            executable,
            module,
            audit: mode.audit,
            benchmark: true,
        }));
        let provider = Arc::new(test);
        let path = self.service.model(&self.spec.model)?;
        let runtime = &provider.runtime;
        let run = async {
            // The Control PID is available only after startup. RAM and adapter usage are global.
            let mut memory = Peaks::default();
            memory.sample(0, self.spec).await?;
            let started = Instant::now();
            let status = tokio::select! {
                result = runtime.start(&path, Some(self.context), mode.drafting, false) => result?,
                result = memory.monitor(0, self.spec) => { result?; bail!("Monitor interrompido") },
            };
            let startup_ms = started.elapsed().as_millis() as u64;
            let mut actual = serde_json::to_value(&status)?;
            actual.as_object_mut().unwrap().remove("base_url");
            let d = &actual["drafting_decision"];
            ensure!(
                status.phase == "ready"
                    && status.context == Some(self.context)
                    && d["engine_generation"].is_number()
                    && d["effective"].is_string(),
                "Perfil efetivo desconhecido"
            );
            let (pid, log) = runtime
                .observation()
                .await
                .context("Processo indisponível")?;
            memory.sample(pid, self.spec).await?;
            let read_log =
                || -> Result<String> { Ok(String::from_utf8_lossy(&fs::read(&log)?).into_owned()) };
            let initial = read_log()?;
            let line = initial
                .lines()
                .rev()
                .find(|s| s.contains("engine started:"))
                .context("Sem evidência de inicialização")?;
            if suite == Suite::Drafting {
                let args = line.split_whitespace().collect::<Vec<_>>();
                ensure!(
                    args.windows(2).any(|a| a == ["--suffix-draft", "0"])
                        && args.iter().filter(|a| **a == "--suffix-draft").count() == 1,
                    "O Control não desativou a previsão por sufixo."
                );
            }
            ensure!(
                (line.contains("--kv int8")
                    || (suite == Suite::Drafting
                        && cfg!(target_os = "macos")
                        && actual["launch_profile"]["configured_kv"] == "int8"
                        && !line.contains("--kv ")))
                    && line
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .windows(2)
                        .any(|a| a == ["--conversation-cache-mib", "0"])
                    && line.contains("trunk40-GSQ-RCO-Q3_K.gguf")
                    && line.contains(inventory::PLE_FILE),
                "Parâmetros de inferência inesperados"
            );
            if mode.variant {
                ensure!(
                    line.contains("engine-kit"),
                    "O Control não usou o executável verificado"
                );
            }
            if let Some(p) = &mode.profile {
                ensure!(
                    line.contains(&format!("--vram-reserve-mib {} ", p.reserve))
                        && (if p.prefill == "auto" {
                            !line.contains("--prefill ") || line.contains("--prefill auto ")
                        } else {
                            line.contains(&format!("--prefill {} ", p.prefill))
                        }),
                    "O Control alterou o perfil solicitado"
                );
            }
            let started_trace = Trace::read(&initial);
            self.event(
                pct,
                name,
                "Aquecendo",
                json!({"startup_ms":startup_ms,"memory":started_trace}),
            )?;
            let url = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
            let address = format!("http://{}", url.local_addr()?);
            let auth = Uuid::new_v4().to_string();
            let mut headers = HeaderMap::new();
            headers.insert("x-engine-session", auth.parse()?);
            let client = reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .default_headers(headers)
                .build()?;
            let isolated = provider.clone();
            let router = Router::new().route(
                "/chat/stream",
                post(
                    move |h: HeaderMap, Json(req): Json<mlx_ollama_core::ChatRequest>| async move {
                        if h.get("x-engine-session").and_then(|v| v.to_str().ok()) != Some(&auth) {
                            return StatusCode::UNAUTHORIZED.into_response();
                        }
                        let stream = ReceiverStream::new(isolated.stream(req)).map(|event| {
                            let mut bytes = serde_json::to_vec(&event)?;
                            bytes.push(b'\n');
                            Ok::<_, serde_json::Error>(bytes)
                        });
                        Response::builder()
                            .header("Content-Type", "application/x-ndjson; charset=utf-8")
                            .body(Body::from_stream(stream))
                            .unwrap()
                    },
                ),
            );
            let mut cases = if name.starts_with("historico-") {
                bench::cases_historical()
            } else if self.spec.suite == Suite::Runtime && suite == Suite::Probe {
                bench::runtime_probe()
            } else {
                bench::cases(suite)
            };
            if mode.audit {
                cases.truncate(3);
            }
            let measure = async {
                let mut samples = Vec::new();
                let mut progress = fs::File::create(self.dir.join(format!("{name}.ndjson")))?;
                for (i, case) in cases.iter().enumerate() {
                    let row = tokio::select! {
                        result = bench::measure(&client, &address, &self.spec.model, case) =>
                            result.with_context(|| format!("{} {}", name, case.id))?,
                        result = memory.monitor(pid, self.spec) => { result?; bail!("Monitor interrompido") },
                    };
                    if d["effective"] == "mtp" {
                        check_mtp(row.tokens, row.drafts, row.accepted)?;
                    }
                    if suite == Suite::Drafting && d["effective"] == "off" {
                        ensure!(
                            row.drafts.unwrap_or_default() == 0,
                            "Propostas de tokens inesperadas com drafting desligado"
                        );
                    }
                    let usage = memory.sample(pid, self.spec).await?;
                    writeln!(progress, "{}", serde_json::to_string(&row)?)?;
                    self.event(
                        pct,
                        name,
                        &format!("{} / {} · {}", i + 1, cases.len(), case.id),
                        json!({"sample":row,"usage":usage}),
                    )?;
                    samples.push(row);
                }
                Ok::<_, anyhow::Error>(samples)
            };
            let samples = tokio::select! {
                result=measure=>result?,
                res=async{axum::serve(url,router).await}=>{res?;bail!("Servidor de teste interrompido")},
            };
            let verified = serde_json::to_value(runtime.verified_status().await)?;
            ensure!(
                verified["drafting_decision"]["engine_generation"] == d["engine_generation"]
                    && verified["drafting_decision"]["effective"] == d["effective"]
                    && verified["drafting_decision"]["fingerprint"] == d["fingerprint"],
                "Geração do motor mudou"
            );
            let text = read_log()?;
            if self.spec.suite == Suite::Runtime {
                tuning::verify(&text, mode.profile.as_ref(), &actual)?;
            }
            let trace = Trace::read(&text);
            trace.check(&mode, samples.len())?;
            let diagnostics: Vec<_> = text
                .lines()
                .filter(|s| {
                    s.contains("[mlx-engine]")
                        || s.contains("resident RAM mode:")
                        || s.contains("strata generate: expert arena:")
                        || s.contains("strata generate: expert cache ")
                        || s.contains("ADAPT_FETCH is on")
                        || s.contains("strata serve: STRATA_ADAPT_FETCH=")
                        || s.contains("CpuMoeMissPool: active")
                        || s.contains("prefill: the CPU share")
                        || s.contains("prefill gemm: W8A8")
                        || s.contains("decode expert cache hit rate:")
                })
                .collect();
            fs::write(self.dir.join(format!("{name}.log")), diagnostics.join("\n"))?;
            let result = Trial {
                name: name.into(),
                samples,
                startup_ms,
                trace,
                actual,
                mode,
                memory,
            };
            fs::write(
                self.dir.join(format!("{name}.json")),
                serde_json::to_vec(&result)?,
            )?;
            Ok::<_, anyhow::Error>(result)
        };
        let result = tokio::select! {
            r=run=>r,
            _=self.token.cancelled()=>Err(anyhow!("Construção cancelada ou limite de tempo atingido")),
        };
        let stop = runtime.stop().await;
        let result = result?;
        stop?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_execution_and_parity() {
        let mut mode = Mode {
            module: Some(Module {
                threads: 128,
                digest: "".into(),
                compile_ms: 1,
                bytes: 64,
                reused: false,
            }),
            variant: true,
            audit: true,
            profile: None,
            drafting: None,
        };
        let trace = "[mlx-engine] loaded sm=120 threads=128 audit=1\n\
                     [mlx-engine] down=28371 audited=58103808 mismatches=0\n\
                     [mlx-engine] down=48899 audited=100145152 mismatches=0\n\
                     [mlx-engine] down=68564 audited=140419072 mismatches=0";
        assert!(Trace::read(trace).check(&mode, 3).is_ok());
        assert!(Trace::read(trace).check(&mode, 4).is_err());
        assert!(Trace::read(trace).check(&Mode::default(), 3).is_err());
        for s in [
            trace.replace("threads=128", "threads=256"),
            trace.replace("audit=1", "audit=0"),
            trace.replacen("mismatches=0", "mismatches=1", 1),
            trace.replace("audited=100145152", "audited=100145151"),
            trace.replace("audited=100145152", ""),
            trace.replace(
                "down=48899 audited=100145152",
                "down=28371 audited=58103808",
            ),
            trace.replace("down=68564", "down=18446744073709551615"),
            String::new(),
        ] {
            assert!(Trace::read(&s).check(&mode, 3).is_err());
        }
        mode.audit = false;
        let trace = "[mlx-engine] loaded sm=120 threads=128 audit=0\n\
                     [mlx-engine] down=20551 audited=0 mismatches=0\n\
                     [mlx-engine] down=39538 audited=0 mismatches=0";
        assert!(Trace::read(trace).check(&mode, 2).is_ok());
        assert!(Trace::read(&trace.replace("39538", "20551"))
            .check(&mode, 2)
            .is_err());
    }

    #[test]
    fn mmap_reads_can_have_bytes_without_blobs() {
        let line = "since the start RAM 0 blobs, files 0 blobs 35936.3 MB read (the GGUF in place)";
        let trace = Trace::read(line);
        assert_eq!(trace.file_reads, Some(0));
        assert_eq!(trace.file_mb, 35936.3);
        assert!(trace.used_file_tier());
        assert!(!Trace::read(&line.replace("35936.3", "0.0")).used_file_tier());
    }

    #[test]
    fn reports_expert_arena_separately_from_partial_residency() {
        let trace=Trace::read("strata: sm_120 (ADAPT_FETCH is on because this card has 16 GiB of memory or less)\nstrata generate: expert arena: cudaHostRegister PORTABLE ok\nstrata generate: expert cache 4453 slots, 5.12 GiB of VRAM");
        assert!(trace.full_arena && trace.adaptive_fetch);
        assert_eq!(trace.cache_slots, Some(4453));
        assert!(trace.resident_gib.is_none());
        assert!(!Trace::read("resident RAM: 0 blob reads from the file").used_file_tier());
        assert!(Trace::read("resident RAM: 6167 blob reads from the file").used_file_tier());
        assert!(Trace::read("strata serve: expert tiers: GPU 5183 hits this request; since the start RAM 136675 blobs, files 1420 blobs 2755.8 MB read\nresident RAM: 0 blob reads from the file").used_file_tier());
        for off in ["STRATA_ADAPT_FETCH=2 (the default for this card) is not used in this run (the resident RAM mode)",
                    "STRATA_ADAPT_FETCH is off (the resident RAM mode)"] {
            assert!(!Trace::read(&format!("ADAPT_FETCH is on\nstrata serve: {off}")).adaptive_fetch);
        }
        assert!(!Trace::read("strata generate: expert arena: memory pinning failed").full_arena);
    }

    #[test]
    fn memory_caps_include_system_readings_before_pid_is_available() {
        let spec = Build {
            model: String::new(),
            minutes: 5,
            suite: Suite::Probe,
            min_ram_mib: Some(2048),
            max_vram_mib: Some(11000),
        };
        let mut peaks = Peaks::default();
        let mut sample = inventory::Usage {
            rss_mib: 0,
            available_mib: 2048,
            vram_mib: Some(11000),
        };
        peaks.observe(&sample, &spec).unwrap();
        sample.rss_mib = 5000;
        sample.available_mib = 3000;
        sample.vram_mib = Some(10900);
        peaks.observe(&sample, &spec).unwrap();
        assert_eq!(peaks.min_free_mib, Some(2048));
        assert_eq!(peaks.vram_mib, Some(11000));
        assert_eq!(peaks.rss_mib, 5000);
        sample.available_mib = 2047;
        assert!(peaks.observe(&sample, &spec).is_err());
        sample.available_mib = 2048;
        sample.vram_mib = Some(11001);
        assert!(peaks.observe(&sample, &spec).is_err());
        sample.vram_mib = None;
        assert!(peaks.observe(&sample, &spec).is_err());
    }

    #[test]
    fn long_mtp_generations_require_proposals_not_acceptance() {
        assert!(check_mtp(3, None, None).is_ok());
        assert!(check_mtp(64, Some(10), Some(0)).is_ok());
        assert!(check_mtp(64, Some(0), Some(0)).is_err());
        assert!(check_mtp(128, Some(4), None).is_err());
        assert!(check_mtp(128, Some(4), Some(5)).is_err());
    }
}
