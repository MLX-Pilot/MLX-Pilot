use super::{
    trial::{Mode, Module, Run, Trial},
    *,
};
use tokio::process::Command;

impl Service {
    pub(super) async fn execute(&self, spec: &Build, ctx: &JobCtx) -> Result<Value> {
        let dir = self.run_dir(&ctx.job_id);
        fs::create_dir_all(&dir)?;
        let run = Run {
            service: self,
            spec,
            ctx,
            dir,
            started: Instant::now(),
            context: if matches!(spec.suite, Suite::Extended | Suite::Drafting) {
                8192
            } else {
                4096
            },
            token: ctx.token.child_token(),
        };
        let budget = Duration::from_secs(u64::from(spec.minutes) * 60);
        let token = run.token.clone();
        let timer = tokio::spawn(async move {
            tokio::time::sleep(budget).await;
            token.cancel();
        });
        let mut report = json!({"spec":spec,"abi":compiler::ABI,"trials":[],"comparisons":[]});
        report["conversation_cache_mib"] = json!(0);
        store::record(&self.root, &ctx.job_id, &spec.model, "running", &report)?;
        let result = if spec.suite == Suite::Drafting {
            report["abi"] = json!("strata-drafting-v1");
            run.evaluate_drafting(&mut report).await
        } else {
            run.evaluate(&mut report).await
        };
        // Cancellation and publication have a single commit point, even if the job
        // registry hasn't yet observed the return value from this worker.
        let mut active = self.active.lock().await;
        timer.abort();
        report["elapsed"] = json!(run.started.elapsed().as_secs());
        let state = match &result {
            _ if ctx.is_cancelled() => "cancelled",
            _ if run.token.is_cancelled() => "timeout",
            Ok(true) => "recommended",
            Ok(false) => "no_gain",
            Err(_) => "failed",
        };
        if let Err(ref error) = result {
            report["error"] = json!(format!("{error:#}"));
        }
        if state != "recommended" {
            report.as_object_mut().unwrap().remove("seal");
        }
        report["state"] = json!(state);
        fs::write(
            run.dir.join("report.json"),
            serde_json::to_vec_pretty(&report)?,
        )?;
        store::record(&self.root, &ctx.job_id, &spec.model, state, &report)?;
        if let Some(job) = active.as_mut().filter(|job| job.id == ctx.job_id) {
            job.committed = true;
        }
        result?;
        ensure!(
            !matches!(state, "timeout" | "cancelled"),
            "Tempo esgotado ou trabalho cancelado"
        );
        Ok(json!({"state":state,"id":ctx.job_id}))
    }
}

pub(super) fn score(a: &Trial, b: &Trial) -> Result<bench::Comparison> {
    ensure!(
        a.actual["context"] == b.actual["context"]
            && a.actual["drafting_decision"]["effective"]
                == b.actual["drafting_decision"]["effective"]
            && a.actual["launch_profile"]["configured_kv"]
                == b.actual["launch_profile"]["configured_kv"]
            && a.actual["launch_profile"]["parallel"] == b.actual["launch_profile"]["parallel"],
        "Condições de inferência diferentes"
    );
    let mut result = bench::compare(&a.samples, &b.samples)?;
    check_memory(a, b, &mut result);
    Ok(result)
}

pub(super) fn check_memory(a: &Trial, b: &Trial, result: &mut bench::Comparison) {
    let same_memory = match (a.trace.resident_gib, b.trace.resident_gib) {
        (Some(x), Some(y)) => (x - y).abs() <= 1.0,
        (None, None) => {
            a.trace.full_arena
                && b.trace.full_arena
                && a.trace.cache_slots.is_some()
                && b.trace.cache_slots.is_some()
        }
        _ => false,
    };
    if !same_memory
        || a.trace.adaptive_fetch != b.trace.adaptive_fetch
        || a.trace.used_file_tier() != b.trace.used_file_tier()
    {
        result.reasons.push("expert-memory-regime".into());
        result.eligible = false;
    }
}

impl Run<'_> {
    pub(super) fn save(&self, report: &mut Value, t: &Trial) -> Result<()> {
        report["trials"].as_array_mut().unwrap().push(t.summary());
        store::record(
            &self.service.root,
            &self.ctx.job_id,
            &self.spec.model,
            "running",
            report,
        )
    }

    async fn compile(&self, threads: u32, key: &str) -> Result<Module> {
        self.event(
            if threads == 128 { 4 } else { 6 },
            "CUDA",
            &format!("Compilando Q3_K, {threads} threads"),
            json!({}),
        )?;
        let start = Instant::now();
        if let Some((digest, bytes)) = store::cached(&self.service.root, key)? {
            return Ok(Module {
                threads,
                digest,
                bytes,
                compile_ms: 0,
                reused: true,
            });
        }
        let mut cmd = Command::new(std::env::current_exe()?);
        cmd.args(["--mlx-compile-cuda", &threads.to_string()])
            .kill_on_drop(true)
            .current_dir(&self.dir)
            .env_clear()
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        for key in ["SystemRoot", "WINDIR", "TEMP", "TMP"] {
            if let Some(v) = std::env::var_os(key) {
                cmd.env(key, v);
            }
        }
        #[cfg(windows)]
        cmd.creation_flags(0x08000000);
        let child = cmd.spawn()?;
        #[cfg(windows)]
        let _job = mlx_ollama_core::windows_job::attach_kill_on_close_job(&child)?;
        let output = tokio::select! {
            _=self.token.cancelled()=>bail!("Compilação cancelada"),
            out=tokio::time::timeout(Duration::from_secs(120),child.wait_with_output())=>out??,
        };
        ensure!(
            output.status.success(),
            "Compilação CUDA falhou. {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let bytes = output.stdout;
        let digest = store::commit(&self.service.root, &bytes)?;
        store::cache(&self.service.root, key, &digest)?;
        Ok(Module {
            threads,
            digest,
            bytes: bytes.len(),
            compile_ms: start.elapsed().as_millis() as u64,
            reused: false,
        })
    }

    async fn evaluate(&self, report: &mut Value) -> Result<bool> {
        let origin = &self.service.provider.runtime.root;
        let path = self.service.model(&self.spec.model)?;
        self.event(1, "Inventário", "Verificando hardware e pacote", json!({}))?;
        let hw = inventory::hardware().await.map_err(anyhow::Error::msg)?;
        let device = check_hardware(&hw)?.to_string();
        let info = inventory::inspect(&path).map_err(anyhow::Error::msg)?;
        let (profile, profile_hash) = current_profile(origin, &path, self.context)?;
        let policy = selection::policy(origin)?;
        let plan =
            inventory::plan(&hw, &info, self.context, 1024, 1024).map_err(anyhow::Error::msg)?;
        report["hardware"] = json!(hw);
        report["memory_plan"] = json!(plan);
        report["model_info"] = json!(info);
        report["profile_hash"] = json!(profile_hash);
        ensure!(
            fs2::available_space(&self.dir)? > 1024 * 1024 * 1024,
            "Libere pelo menos 1 GiB no volume de dados."
        );
        self.event(
            3,
            "Verificação",
            "Conferindo binários, pesos e tokenizer",
            json!(plan),
        )?;
        if self.spec.suite == Suite::Runtime {
            report["abi"] = json!(tuning::ABI);
            tuning::preflight(origin, &hw, &profile, &path)?;
        } else {
            report["compiler"] = json!(compiler::compiler_key());
            tokio::task::spawn_blocking(compiler::verify_kit).await??;
        }
        let content = identity(origin, &path, self.token.clone()).await?;
        report["content"] = json!(content);
        if self.spec.suite == Suite::Runtime {
            return self
                .evaluate_profiles(report, &hw, &info, profile_hash, content, policy)
                .await;
        }
        // Reject unsupported executors and numerical drift before spending time on calibration.
        let mut binaries = Vec::new();
        for (idx, threads) in [128, 256].into_iter().enumerate() {
            let key = compiler::hash(
                format!("{}:{content}:{device}:{threads}", compiler::compiler_key()).as_bytes(),
            );
            let module = self.compile(threads, &key).await?;
            let audit = self
                .trial(
                    &format!("auditoria-{threads}"),
                    Mode {
                        variant: true,
                        audit: true,
                        module: Some(module.clone()),
                        profile: None,
                        drafting: None,
                    },
                    Suite::Probe,
                    5 + idx as u8,
                )
                .await?;
            self.save(report, &audit)?;
            binaries.push(module);
        }

        let a = Mode::default();
        let base = self.trial("referencia", a.clone(), Suite::Probe, 7).await?;
        self.save(report, &base)?;
        let mut best_score = (0., 0.);
        let mut best = None;
        for (i, (prefill, reserve)) in [
            ("4096", 1024),
            ("1024", 1536),
            ("1024", 1024),
            ("512", 1024),
            ("256", 1024),
            ("auto", 1024),
        ]
        .into_iter()
        .enumerate()
        {
            if bench::profile_with(&profile, prefill, reserve)? == profile
                || inventory::plan(
                    &hw,
                    &info,
                    self.context,
                    prefill.parse().unwrap_or_default(),
                    reserve,
                )
                .is_err()
            {
                continue;
            }
            let p = Profile {
                prefill: prefill.into(),
                reserve,
                tuning: None,
            };
            let mode = Mode {
                profile: Some(p.clone()),
                ..Mode::default()
            };
            let t = self
                .trial(
                    &format!("perfil-{prefill}-{reserve}"),
                    mode,
                    Suite::Probe,
                    8 + i as u8 * 2,
                )
                .await?;
            self.save(report, &t)?;
            let comparison = score(&base, &t)?;
            let rank = (comparison.total_speedup, comparison.speedup);
            if comparison.eligible && rank > best_score {
                best = Some(p);
                best_score = rank;
            }
            report["comparisons"]
                .as_array_mut()
                .unwrap()
                .push(json!({"base":base.name,"candidate":t.name,"score":comparison}));
        }
        let b = Mode {
            profile: best.clone(),
            ..Mode::default()
        };
        let d = Mode {
            variant: true,
            ..b.clone()
        };
        let control = self
            .trial("controle-sem-modulo", d.clone(), Suite::Probe, 22)
            .await?;
        self.save(report, &control)?;
        let mut winner = None;
        let mut fastest = (0.0, 0.0);
        let mut qualifying = false;
        for (i, module) in binaries.into_iter().enumerate() {
            let threads = module.threads;
            let c = Mode {
                module: Some(module),
                ..d.clone()
            };
            let t = self
                .trial(
                    &format!("kernel-{threads}"),
                    c.clone(),
                    Suite::Probe,
                    28 + i as u8 * 7,
                )
                .await?;
            self.save(report, &t)?;
            let comparison = score(&control, &t)?;
            let rank = (comparison.total_speedup, comparison.speedup);
            if (comparison.eligible, rank) > (qualifying, fastest) {
                qualifying = comparison.eligible;
                fastest = rank;
                winner = Some(c);
            }
            report["comparisons"]
                .as_array_mut()
                .unwrap()
                .push(json!({"base":control.name,"candidate":t.name,"score":comparison}));
        }

        let c = winner.context("Sem kernel executável")?;
        let module = c.module.as_ref().unwrap();
        let mut eligible = qualifying;
        report["passed_ablation"] = json!(qualifying);
        if self.spec.suite == Suite::Full {
            for (idx, mode) in [a.clone(), b.clone(), c.clone()].into_iter().enumerate() {
                let t = self
                    .trial(
                        &format!("historico-{}", ["A", "B", "C"][idx]),
                        mode,
                        Suite::Full,
                        36 + idx as u8,
                    )
                    .await?;
                self.save(report, &t)?;
            }
        }
        let mut first = None;
        for round in 0..2 {
            let mut rows = Vec::new();
            for (n, index) in if round == 0 { [0, 1, 2] } else { [2, 1, 0] }
                .into_iter()
                .enumerate()
            {
                let name = format!("{}{}", ["A", "B", "C"][index], round + 1);
                let t = self
                    .trial(
                        &name,
                        [&a, &b, &c][index].clone(),
                        self.spec.suite,
                        40 + (round * 3 + n) as u8 * 9,
                    )
                    .await?;
                self.save(report, &t)?;
                rows.push(t);
            }
            rows.sort_by(|a, b| a.name.cmp(&b.name));
            if let Some(ref previous) = first {
                let stable = score(previous, &rows[0])?;
                eligible &= stable.changed_answers.is_empty()
                    && stable.unstable_reference.is_empty()
                    && !stable.reasons.iter().any(|s| s == "expert-memory-regime");
                report["repeatability"] = json!(stable);
            }
            for (from, to) in [(0, 1), (0, 2), (1, 2)] {
                let comparison = score(&rows[from], &rows[to])?;
                if to == 2 {
                    eligible &= comparison.eligible
                        && comparison.changed_answers.is_empty()
                        && comparison.unstable_reference.is_empty();
                }
                report["comparisons"].as_array_mut().unwrap().push(
                    json!({"base":rows[from].name,"candidate":rows[to].name,"score":comparison}),
                );
            }
            first = Some(rows.remove(0));
        }
        self.event(
            97,
            "Validação",
            "Conferindo evidências e perfil original",
            json!({}),
        )?;
        ensure!(
            profile_hash == current_profile(origin, &path, self.context)?.1,
            "O perfil original mudou durante o teste."
        );
        let m = Manifest {
            model: self.spec.model.clone(),
            device,
            content,
            executor: Executor::Cuda {
                compiler: compiler::compiler_key(),
                digest: module.digest.clone(),
                threads: module.threads,
            },
            profile_hash,
            policy,
            drafting: serde_json::from_value(
                base.actual["drafting_decision"]["effective"].clone(),
            )?,
            profile: best,
            run: self.ctx.job_id.clone(),
            context: self.context,
        };
        report["plan"] = json!({"manifest":m,"symbol":"mlx_q3_down","grid_x":2048*16/module.threads,
            "input":"Q8_1","weights":"Q3_K","shape":[512,2048],"fallback":"native","layers":info.q3_layers});
        if eligible {
            validate(origin, &path, &m, self.token.clone()).await?;
            report["seal"] = json!(store::seal(&m)?);
        }
        self.event(
            100,
            "Finalizado",
            if eligible {
                "Motor recomendado. Aguardando aplicação manual."
            } else {
                "Sem ganho comprovado. Configuração original preservada."
            },
            json!({}),
        )?;
        Ok(eligible)
    }
}
