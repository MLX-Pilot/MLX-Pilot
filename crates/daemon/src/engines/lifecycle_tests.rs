//! Manual Windows hardware test. The overlay is a test fixture, never a benchmark recommendation.
use super::*;
use mlx_ollama_core::ModelProvider;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "requires an isolated prepared Strata copy, build kit and RTX 5070"]
async fn private_overlay_chat_agent_fallback_and_restore() -> Result<()> {
    let data =
        PathBuf::from(std::env::var_os("MLX_ENGINE_TEST_DATA").context("isolated data required")?);
    let models = PathBuf::from(
        std::env::var_os("MLX_ENGINE_TEST_MODELS").context("model directory required")?,
    );
    let root = data.join("engines");
    let origin = data.join("strata");
    ensure!(
        data.join("prepared.sha256").is_file() && !root.try_exists()?,
        "Use fresh private staging"
    );
    let model = std::env::var("MLX_ENGINE_TEST_MODEL")?;
    let provider = Arc::new(StrataProvider::new(
        origin.clone(),
        models,
        data.join("downloads"),
    )?);
    register(provider.clone());
    let service = LOCAL.get().unwrap();
    let path = service.model(&model)?;
    let profile_hash = current_profile(&origin, &path, 4096)?.1;
    ensure!(
        fs::read_to_string(data.join("prepared.sha256"))?.trim() == profile_hash,
        "Different profile"
    );
    let hardware = inventory::hardware().await.map_err(anyhow::Error::msg)?;
    let digest = store::commit(&root, &compiler::compile(128)?)?;
    let id = "hardware-lifecycle-fixture".to_owned();
    let m = Manifest {
        model: model.clone(),
        device: check_hardware(&hardware)?.to_owned(),
        policy: selection::policy(&origin)?,
        drafting: crate::strata_runtime::Drafting::Mtp,
        content: identity(&origin, &path, CancellationToken::new()).await?,
        executor: Executor::Cuda {
            compiler: compiler::compiler_key(),
            digest: digest.clone(),
            threads: 128,
        },
        profile_hash: profile_hash.clone(),
        profile: None,
        run: id.clone(),
        context: 4096,
    };
    let fixture = json!({"test_fixture":true,"seal":store::seal(&m)?});
    store::record(&root, &id, &model, "no_gain", &fixture)?;
    let apply = || Request::Apply {
        model: model.clone(),
        revision: 0,
        id: id.clone(),
    };
    assert!(service.action(apply()).await.is_err());
    store::record(&root, &id, &model, "recommended", &fixture)?;
    service.action(apply()).await?;
    assert_eq!(store::binding(&root, &model)?.1, Some(id.clone()));
    let runtime = &provider.runtime;
    let start = || runtime.start(&path, Some(4096), None, false);
    let status = serde_json::to_value(start().await?)?;
    ensure!(
        status["engine_run"] == id,
        "Overlay rejected: {}",
        status["engine_fallback"]
    );
    let restore = || Request::Restore {
        model: model.clone(),
        revision: 1,
    };
    assert!(service.action(restore()).await.is_err());
    let request = json!({"model_id":model,"messages":[{"role":"user","content":"Qual a capital da França? Responda em uma frase."}],
        "options":{"max_tokens":64,"temperature":0.0,"thinking":false}});
    let mut receiver = provider.stream(serde_json::from_value(request.clone())?);
    let (mut text, mut done) = (String::new(), false);
    while let Some(event) = receiver.recv().await {
        match event.event.as_str() {
            "done" => done = true,
            "answer_delta" => text.push_str(&event.delta.unwrap_or_default()),
            "error" => bail!("Stream error: {:?}", event.message),
            _ => {}
        }
    }
    ensure!(
        done && text.to_lowercase().contains("paris"),
        "Missing streamed completion"
    );
    let response = provider
        .chat_with_tools(serde_json::from_value(request)?)
        .await?;
    ensure!(response.model_id == model, "Wrong model in agent provider");
    let (_, log) = runtime.observation().await.unwrap();
    let trace = fs::read_to_string(log)?;
    let counters = trace
        .lines()
        .filter(|s| s.contains("[mlx-engine] down="))
        .collect::<Vec<_>>();
    ensure!(
        counters.len() == 2
            && counters
                .iter()
                .all(|s| s.contains("mismatches=0") && !s.contains("down=0 ")),
        "missing GPU evidence"
    );
    println!("chat and tool-capable provider {counters:?}");
    runtime.stop().await?;
    let object = store::object(&root, &digest)?;
    fs::write(object, b"test damage")?;
    let fallback = serde_json::to_value(start().await?)?;
    assert!(fallback["engine_run"].is_null() && fallback["engine_fallback"].is_string());
    runtime.stop().await?;
    service.action(restore()).await?;
    assert_eq!(store::binding(&root, &model)?, (2, None, None));
    let restored = serde_json::to_value(start().await?)?;
    assert!(restored["engine_run"].is_null() && restored["engine_fallback"].is_null());
    runtime.stop().await?;
    assert_eq!(profile_hash, current_profile(&origin, &path, 4096)?.1);
    store::record(
        &root,
        &id,
        &model,
        "test_fixture",
        &json!({"test_fixture":true}),
    )?;
    Ok(())
}

/// Replay the finished desktop's A/B/C in an isolated, identically configured
/// Strata installation. Never publish or activate a test result.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "requires a private Windows desktop campaign with real CUDA evidence"]
async fn replay_desktop_finalists_without_webview() -> Result<()> {
    use super::trial::{Mode, Module, Run};
    let data =
        PathBuf::from(std::env::var_os("MLX_ENGINE_TEST_DATA").context("isolated data required")?);
    let models = PathBuf::from(
        std::env::var_os("MLX_ENGINE_TEST_MODELS").context("model directory required")?,
    );
    let source = Uuid::parse_str(&std::env::var("MLX_ENGINE_TEST_RUN")?)?.to_string();
    let origin = data.join("strata");
    let service = Service::new(Arc::new(StrataProvider::new(
        origin.clone(),
        models,
        data.join("downloads"),
    )?));
    let _lock = store::lock(&service.root)?;
    let desktop: Value =
        serde_json::from_slice(&fs::read(service.run_dir(&source).join("report.json"))?)?;
    let m: Manifest = serde_json::from_value(desktop["plan"]["manifest"].clone())?;
    let spec: Build = serde_json::from_value(desktop["spec"].clone())?;
    let Executor::Cuda {
        compiler,
        digest,
        threads,
    } = &m.executor
    else {
        bail!("Not a CUDA campaign")
    };
    ensure!(
        m.run == source
            && m.model == spec.model
            && m.context == 4096
            && spec.suite == Suite::Full
            && desktop["conversation_cache_mib"] == 0
            && *compiler == compiler::compiler_key()
            && matches!(threads, 128 | 256),
        "A matching full campaign is required"
    );
    ensure!(
        fs::read_to_string(data.join("prepared.sha256"))?.trim() == m.profile_hash,
        "Use an isolated copy"
    );
    // The report is not trusted as an executable source. Reproduce the CUBIN from audited local code.
    let bytes = compiler::compile(*threads)?;
    ensure!(compiler::hash(&bytes) == *digest, "Different CUDA image");
    let token = CancellationToken::new();
    let path = service.model(&m.model)?;
    let _verified = validate(&origin, &path, &m, token.clone()).await?;
    let ctx = JobCtx {
        job_id: Uuid::new_v4().to_string(),
        token: token.clone(),
        progress_tx: tokio::sync::broadcast::channel(1).0,
    };
    let dir = data.join(format!("replay-{}", ctx.job_id));
    fs::create_dir(&dir)?;
    println!("replay {}", dir.display());
    let run = Run {
        service: &service,
        spec: &spec,
        ctx: &ctx,
        dir,
        started: Instant::now(),
        context: m.context,
        token: token.clone(),
    };
    let a = Mode::default();
    let b = Mode {
        profile: m.profile.clone(),
        ..Mode::default()
    };
    let c = Mode {
        variant: true,
        module: Some(Module {
            threads: *threads,
            digest: digest.clone(),
            bytes: bytes.len(),
            compile_ms: 0,
            reused: true,
        }),
        ..b.clone()
    };
    let timer = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(7200)).await;
        token.cancel();
    });
    for (i, mode) in [&a, &b, &c].into_iter().enumerate() {
        run.trial(
            &format!("historico-{}", ["A", "B", "C"][i]),
            mode.clone(),
            Suite::Full,
            5,
        )
        .await?;
    }
    let mut scores = Vec::new();
    for (round, order) in [[0, 1, 2], [2, 1, 0]].iter().enumerate() {
        let mut rows = Vec::new();
        for &index in order {
            let name = format!("{}{}", ["A", "B", "C"][index], round + 1);
            let row = run
                .trial(
                    &name,
                    [&a, &b, &c][index].clone(),
                    Suite::Full,
                    20 + 30 * round as u8,
                )
                .await?;
            let original: Value = serde_json::from_slice(&fs::read(
                service.run_dir(&source).join(format!("{name}.json")),
            )?)?;
            let before: Vec<Sample> = serde_json::from_value(original["samples"].clone())?;
            ensure!(
                original["mode"]["profile"] == json!(row.mode.profile)
                    && original["mode"]["module"]["digest"]
                        == json!(row.mode.module.as_ref().map(|module| &module.digest))
                    && original["actual"]["drafting_decision"]["effective"]
                        == row.actual["drafting_decision"]["effective"],
                "Finalist changed"
            );
            scores.push(
                json!({"trial":name,"desktop_to_headless":bench::compare(&before,&row.samples)?}),
            );
            rows.push(row);
        }
        rows.sort_by(|a, b| a.name.cmp(&b.name));
        scores.push(
            json!({"round":round+1,"a_to_c":bench::compare(&rows[0].samples,&rows[2].samples)?,
              "b_to_c":bench::compare(&rows[1].samples,&rows[2].samples)?}),
        );
    }
    timer.abort();
    assert_eq!(current_profile(&origin, &path, 4096)?.1, m.profile_hash);
    fs::write(
        run.dir.join("report.json"),
        serde_json::to_vec_pretty(&json!({
            "source":source,"comparisons":scores,"elapsed":run.started.elapsed().as_secs()
        }))?,
    )?;
    Ok(())
}
