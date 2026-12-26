use super::*;

#[test]
fn binding_rechecks_state_and_model_inside_transaction() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    record(root, "original", "model", "recommended", &json!({}))?;
    switch(root, "model", 0, Some("original"), false)?;
    record(root, "foreign", "other", "recommended", &json!({}))?;
    assert!(switch(root, "model", 1, Some("foreign"), false).is_err());
    for state in [
        "running",
        "failed",
        "cancelled",
        "timeout",
        "interrupted",
        "no_gain",
    ] {
        record(root, "candidate", "model", state, &json!({}))?;
        assert!(switch(root, "model", 1, Some("candidate"), false).is_err());
        assert_eq!(binding(root, "model")?, (1, Some("original".into()), None));
    }
    record(root, "candidate", "model", "recommended", &json!({}))?;
    switch(root, "model", 1, Some("candidate"), false)?;
    record(root, "original", "model", "failed", &json!({}))?;
    assert!(switch(root, "model", 2, Some("original"), true).is_err());
    assert_eq!(
        binding(root, "model")?,
        (2, Some("candidate".into()), Some("original".into()))
    );
    Ok(())
}

#[test]
fn concurrent_writers_cannot_reuse_a_revision_after_restore() -> Result<()> {
    use std::sync::Barrier;

    let dir = tempfile::tempdir()?;
    let root = dir.path();
    assert_eq!(history(root)?, json!([]));
    assert_eq!(binding(root, "model")?, (0, None, None));
    assert!(!root.join("engines.sqlite").exists());

    for run in ["original", "alpha", "beta"] {
        record(root, run, "model", "recommended", &json!({}))?;
    }
    switch(root, "model", 0, Some("original"), false)?;
    let barrier = Barrier::new(2);
    let writes = std::thread::scope(|scope| {
        let handles = ["alpha", "beta"].map(|id| {
            let barrier = &barrier;
            scope.spawn(move || {
                barrier.wait();
                switch(root, "model", 1, Some(id), false).map(|_| id)
            })
        });
        handles.map(|h| h.join().unwrap())
    });
    let winners: Vec<_> = writes.into_iter().flatten().collect();
    assert_eq!(winners.len(), 1);
    let (revision, active, previous) = binding(root, "model")?;
    assert_eq!(revision, 2);
    assert_eq!(active.as_deref(), Some(winners[0]));
    assert_eq!(previous.as_deref(), Some("original"));
    assert!(switch(root, "model", revision, active.as_deref(), false).is_err());
    assert!(switch(root, "model", revision, Some("missing"), false).is_err());

    // Each store operation opens a fresh SQLite connection, including after rollback.
    switch(root, "model", revision, previous.as_deref(), true)?;
    assert_eq!(binding(root, "model")?, (3, Some("original".into()), None));
    assert!(switch(root, "model", 1, Some("beta"), false).is_err());
    switch(root, "model", 3, None, true)?;
    assert_eq!(binding(root, "model")?, (4, None, None));
    assert_eq!(binding(root, "other")?, (0, None, None));
    Ok(())
}

#[test]
fn recovery_observes_live_build_process() -> Result<()> {
    const CHILD: &str = "MLX_PILOT_LOCK_TEST_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let root = Path::new(".");
        assert!(root.join("engines.sqlite").is_file());
        assert!(lock(root).is_err());
        assert_eq!(history(root)?[0]["state"], "running");
        println!("external-lock-observed");
        return Ok(());
    }
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let guard = lock(root)?;
    record(root, "previous", "model", "no_gain", &json!({}))?;
    record(root, "build", "model", "running", &json!({"steps": 3}))?;

    let mut command = std::process::Command::new(std::env::current_exe()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command
        .args([
            "storage_tests::recovery_observes_live_build_process",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .current_dir(root)
        .output()?;
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("external-lock-observed"));

    drop(guard);
    let recovered = history(root)?;
    assert_eq!(recovered[0]["state"], "interrupted");
    assert_eq!(recovered[0]["steps"], 3);
    assert_eq!(recovered[1]["state"], "no_gain");
    assert_eq!(history(root)?, recovered);
    assert_eq!(binding(root, "model")?, (0, None, None));
    Ok(())
}

// Structural bytes for the on-disk integrity checks only. Never loaded into CUDA.
fn cache_fixture() -> Vec<u8> {
    let mut bytes = vec![0; 64];
    bytes[..6].copy_from_slice(b"\x7fELF\x02\x01");
    bytes[8] = 8;
    bytes[18] = 190;
    bytes[49] = 120;
    bytes.extend_from_slice(b"mlx_q3_down\0");
    bytes
}

#[test]
fn cache_detects_missing_or_replaced_bytes_without_overwriting_them() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let data = cache_fixture();
    let digest = compiler::hash(&data);
    assert!(open_module(root, &digest).is_err());
    assert!(commit(root, b"not an object").is_err());
    assert_eq!(commit(root, &data)?, digest);
    assert_eq!(commit(root, &data)?, digest);
    let (path, file) = open_module(root, &digest)?;
    assert_eq!(file.metadata()?.len(), data.len() as u64);
    #[cfg(windows)]
    assert!(fs::write(&path, b"replaced").is_err());
    drop(file);

    let mut changed = data.clone();
    changed[63] ^= 1;
    compiler::check_cubin(&changed)?;
    fs::write(&path, &changed)?;
    assert!(open_module(root, &digest).is_err());
    assert!(commit(root, &data).is_err());
    assert_eq!(fs::read(&path)?, changed);

    fs::write(&path, &data[..32])?;
    assert!(open_module(root, &digest).is_err());
    fs::remove_file(&path)?;
    assert!(open_module(root, &digest).is_err());
    Ok(())
}

#[cfg(windows)]
#[test]
fn manifest_requires_recommendation_and_matching_sealed_identity() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut manifest = Manifest {
        run: "one".into(),
        model: "model".into(),
        profile: None,
        profile_hash: compiler::hash(b"profile"),
        policy: compiler::hash(b"overrides"),
        drafting: crate::strata_runtime::Drafting::Mtp,
        executor: Executor::Cuda {
            compiler: compiler::compiler_key(),
            digest: compiler::hash(&cache_fixture()),
            threads: 128,
        },
        content: compiler::hash(b"content"),
        device: "device".into(),
        context: 4096,
    };
    let mut bytes = seal(&manifest)?;
    let report = json!({"seal": bytes});
    for state in [
        "running",
        "failed",
        "cancelled",
        "timeout",
        "interrupted",
        "no_gain",
    ] {
        record(root, "one", "model", state, &report)?;
        assert!(load(root, "one", "model").is_err());
    }
    record(root, "one", "model", "recommended", &report)?;
    let saved = load(root, "one", "model")?;
    assert_eq!(
        serde_json::to_value(&saved)?,
        serde_json::to_value(&manifest)?
    );

    record(root, "two", "model", "recommended", &report)?;
    assert!(load(root, "two", "model").is_err());
    assert!(load(root, "one", "other").is_err());

    let end = bytes.len() - 1;
    bytes[end] ^= 1;
    record(root, "one", "model", "recommended", &json!({"seal": bytes}))?;
    assert!(load(root, "one", "model").is_err());
    if let Executor::Cuda { compiler, .. } = &mut manifest.executor {
        *compiler = "prior-revision".into();
    }
    record(
        root,
        "one",
        "model",
        "recommended",
        &json!({"seal": seal(&manifest)?}),
    )?;
    assert!(load(root, "one", "model").is_err());
    assert_eq!(binding(root, "model")?, (0, None, None));
    Ok(())
}

#[cfg(windows)]
#[test]
fn cache_seal_is_bound_to_its_key_and_revalidated_on_reopen() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let bytes = cache_fixture();
    let digest = commit(root, &bytes)?;
    assert!(cached(root, "sm120-128")?.is_none());
    cache(root, "sm120-128", &digest)?;
    assert_eq!(
        cached(root, "sm120-128")?,
        Some((digest.clone(), bytes.len()))
    );
    open(root)?.execute(
        "INSERT INTO modules SELECT 'sm120-256', seal FROM modules WHERE key='sm120-128'",
        [],
    )?;
    assert!(cached(root, "sm120-256").is_err());
    open(root)?.execute("UPDATE modules SET seal=X'00' WHERE key='sm120-256'", [])?;
    assert!(cached(root, "sm120-256")?.is_none());
    fs::remove_file(object(root, &digest)?)?;
    assert!(cached(root, "sm120-128")?.is_none());
    commit(root, &bytes)?;
    cache(root, "sm120-128", &digest)?;
    fs::write(object(root, &digest)?, b"damaged")?;
    assert!(cached(root, "sm120-128")?.is_none());
    assert!(object(root, &digest).is_err());
    assert_eq!(commit(root, &bytes)?, digest);
    Ok(())
}
