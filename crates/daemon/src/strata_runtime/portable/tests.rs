use super::*;
use std::future::ready;

const NAME: &str = "strata-qwen4-35b-a3b-gsq-rco-q3_k_xxs.json";
const MANUAL: &[u8] = b"{\"drafting\":\"mtp\",\"mtp\":true,\"qwen4_mtp_mode\":\"on\"}\r\n";

fn files(folder: &Path) -> kquant::Files {
    fs::create_dir_all(folder).unwrap();
    let model = folder.join("Qwen4-35B-A3B-GSQ-RCO-Q3_K_XXS-00001-of-00002.gguf");
    let ple = folder.join("table.gguf");
    fs::write(&model, b"model").unwrap();
    fs::write(&ple, b"table").unwrap();
    serde_json::from_value(json!({"shard1":model, "shard2":ple})).unwrap()
}

fn folder(root: &Path, f: &kquant::Files, context: u32) -> PathBuf {
    let dir = text_profile_dir(root, &f.shard1, context, Drafting::Auto);
    fs::create_dir_all(&dir).unwrap();
    dir
}

async fn lookup(
    dir: &Path,
    f: &kquant::Files,
    host: Option<&str>,
) -> Result<Option<Pending>, ProviderError> {
    let path = dir.join(NAME);
    let mut local = fs::read(&path).ok().map(|bytes| (path, bytes));
    prepare(
        dir,
        f,
        4096,
        &mut local,
        &CancellationToken::new(),
        ready(host.map(str::to_owned)),
    )
    .await
}

async fn assert_reopen_and_context_isolation(
    root: &Path,
    files: &kquant::Files,
    source: &Path,
    target: &Path,
    host: &str,
) {
    let snapshot = || {
        [source, target].map(|path| {
            (
                fs::read(path).unwrap(),
                fs::read(path.with_file_name(RECORD)).unwrap(),
            )
        })
    };
    let before = snapshot();
    for context in [4096, 8192] {
        let dir = folder(root, files, context);
        let mut local = profile_from_dir(&dir).ok().map(|path| {
            let bytes = fs::read(&path).unwrap();
            (path, bytes)
        });
        let expected = (context == 4096).then(|| (target.to_owned(), fs::read(target).unwrap()));
        assert_eq!(local, expected);
        assert!(prepare(
            &dir,
            files,
            context,
            &mut local,
            &CancellationToken::new(),
            ready(Some(host.to_owned())),
        )
        .await
        .unwrap()
        .is_none());
        assert_eq!(local, expected);
        assert_eq!(snapshot(), before);
        if context == 8192 {
            assert!(candidates(&dir, context).unwrap().is_empty());
            assert!(fs::read_dir(&dir).unwrap().next().is_none());
        }
    }
}

#[test]
fn windows_upgrade_fixtures_and_metal_are_restricted_to_portable_settings() {
    let path = Path::new(
        r"\\?\D:\a\_temp\upgrade-evidence\state\models\Q3_K\Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf",
    );
    let root = Path::new("strata");
    let dir = text_profile_dir(root, path, 4096, Drafting::Auto);
    assert_eq!(
        dir.file_name().unwrap(),
        "2fc7ff97ca1378b83a34c3b953058add052da0db560668f3bd7b805e58316432-4096"
    );
    assert_ne!(dir, text_profile_dir(root, path, 4096, Drafting::Mtp));
    for mode in ["mtp", "dflash2"] {
        let clean = json!({"mtp":true, "qwen4_mtp_mode":"on", "drafting":mode,
            "user_args":["--prefill","1024","--vram-reserve-mib","1536","--spec","3"]});
        let mut input = clean.clone();
        input["exe"] = json!("private");
        input["env"] = json!({"TOKEN":"secret"});
        input["args"] = json!(["--native", "old"]);
        let bytes = serde_json::to_vec(&input).unwrap();
        assert_eq!(preferences(&bytes, false), Some(clean));
        assert!(preferences(&bytes, true).is_none());
        for args in [
            json!(["--spec"]),
            json!(["--exe", "path"]),
            json!(["--spec", "3", "--spec", "4"]),
            json!(["--prefill", "9999"]),
        ] {
            input["user_args"] = args;
            assert!(preferences(&serde_json::to_vec(&input).unwrap(), false).is_none());
        }
    }
    assert!(preferences(br#"{"drafting":"off"}"#, true).is_none());
    assert_eq!(
        preferences(
            br#"{"drafting":"off","mtp":false,"qwen4_mtp_mode":"auto"}"#,
            true
        ),
        preferences(br#"{"mtp":false}"#, true)
    );
    assert!(preferences(br#"{"mtp":false,"qwen4_mtp_mode":"on"}"#, true).is_none());
    assert_eq!(
        preferences(br#"{"mtp":false,"drafting":"off"}"#, true).unwrap()["mtp"],
        false
    );
    assert!(preferences(
        br#"{"mtp":true,"qwen4_mtp_mode":"on","drafting":"dflash2"}"#,
        true
    )
    .is_none());
}

#[tokio::test]
async fn move_is_verified_idempotent_and_never_overwrites_a_concurrent_edit() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let a = files(&root.join("A"));
    let source = folder(&root, &a, 4096);
    let path = source.join(NAME);
    fs::write(&path, MANUAL).unwrap();
    let b = files(&root.join("B"));
    let target = folder(&root, &b, 4096);
    let pending = lookup(&source, &a, Some("GPU")).await.unwrap().unwrap();
    assert!(!source.join(RECORD).exists());
    assert!(lookup(&target, &b, Some("GPU")).await.unwrap().is_none());
    pending.publish().unwrap();
    assert!(lookup(&target, &b, None).await.unwrap().is_none());
    assert!(lookup(&target, &b, Some("other")).await.unwrap().is_none());
    assert!(lookup(&source, &a, Some("other")).await.is_err());
    for changed in [&b.shard1, &b.shard2] {
        let original = fs::read(changed).unwrap();
        fs::write(changed, b"other").unwrap();
        assert!(lookup(&target, &b, Some("GPU")).await.unwrap().is_none());
        fs::write(changed, original).unwrap();
    }
    let lock = path.with_extension("json.calibrating");
    fs::write(&lock, MANUAL).unwrap();
    assert!(lookup(&target, &b, Some("GPU")).await.unwrap().is_none());
    fs::remove_file(lock).unwrap();
    let pending = lookup(&target, &b, Some("GPU")).await.unwrap().unwrap();
    assert!(pending.check_backend(&json!({"backend":"sycl"})).is_err());
    let dest = target.join(NAME);
    assert!(!dest.exists());
    fs::write(&dest, b"new").unwrap();
    assert!(pending.publish().is_err());
    assert_eq!(fs::read(&dest).unwrap(), b"new");
    fs::remove_file(&dest).unwrap();
    lookup(&target, &b, Some("GPU"))
        .await
        .unwrap()
        .unwrap()
        .publish()
        .unwrap();
    assert_eq!(fs::read(&path).unwrap(), MANUAL);
    assert_eq!(
        preferences(&fs::read(&dest).unwrap(), false),
        preferences(MANUAL, false)
    );
    assert_reopen_and_context_isolation(&root, &b, &path, &dest, "GPU").await;
    fs::write(source.join(RECORD), b"{}").unwrap();
    assert!(lookup(&source, &a, Some("GPU")).await.is_err());
}

#[tokio::test]
async fn edited_and_conflicting_sources_cannot_silently_win() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let a = files(&root.join("A"));
    let b = files(&root.join("B"));
    let c = files(&root.join("C"));
    let src = folder(&root, &a, 4096);
    let other = folder(&root, &b, 4096);
    let dest = folder(&root, &c, 4096);
    fs::write(src.join(NAME), MANUAL).unwrap();
    lookup(&src, &a, Some("GPU"))
        .await
        .unwrap()
        .unwrap()
        .publish()
        .unwrap();
    fs::write(src.join(NAME), br#"{"mtp":false}"#).unwrap();
    assert!(lookup(&dest, &c, Some("GPU")).await.unwrap().is_none());
    lookup(&src, &a, Some("GPU"))
        .await
        .unwrap()
        .unwrap()
        .publish()
        .unwrap();
    assert!(lookup(&dest, &c, Some("GPU")).await.unwrap().is_some());
    fs::write(other.join(NAME), MANUAL).unwrap();
    lookup(&other, &b, Some("GPU"))
        .await
        .unwrap()
        .unwrap()
        .publish()
        .unwrap();
    assert!(lookup(&dest, &c, Some("GPU")).await.unwrap().is_none());
    assert!(!dest.join(NAME).exists());
}

#[tokio::test]
async fn dflash_needs_an_intact_compatible_source_and_an_empty_destination() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let a = files(&root.join("A"));
    let b = files(&root.join("B"));
    let src = folder(&root, &a, 8192);
    let target = folder(&root, &b, 8192);
    let bytes =
        br#"{"mtp":true,"qwen4_mtp_mode":"on","drafting":"dflash2","user_args":["--spec","3"]}"#;
    fs::write(src.join(NAME), bytes).unwrap();
    let record = Binding {
        schema: 1,
        scope: "cuda-8192".into(),
        weights: "model".into(),
        profile: hash(bytes),
        local_stamp: "original".into(),
    };
    publish_file(
        &src.join(RECORD),
        &serde_json::to_vec(&record).unwrap(),
        None,
    )
    .unwrap();
    let choices = candidates(&target, 8192).unwrap();
    assert!(select(&choices, NAME, "cuda-8192", "model", false).is_some());
    assert!(select(&choices, NAME, "cuda-8192", "model", true).is_none());
    assert!(select(&choices, NAME, "cuda-4096", "model", false).is_none());
    fs::write(src.join("strata-other.json"), bytes).unwrap();
    assert!(select(&choices, NAME, "cuda-8192", "model", false).is_none());
    fs::write(target.join("strata-other.json"), bytes).unwrap();
    assert!(lookup(&target, &b, Some("GPU")).await.is_err());
    assert!(!target.join(NAME).exists());
}

#[tokio::test]
#[ignore = "uses a real Q3_K and Q8_0 pair and the local CUDA or Metal inventory"]
async fn physical_profile_move() {
    let model =
        PathBuf::from(std::env::var_os("MLX_ENGINE_TEST_MODEL").expect("absolute path to Q3_K"))
            .canonicalize()
            .unwrap();
    let tmp = tempfile::tempdir_in(model.parent().unwrap()).unwrap();
    let root = tmp.path();
    let mut previous = None;
    let name = "strata-qwen4-35b-a3b-gsq-rco-q3_k.json";
    let mode = if cfg!(target_os = "macos") {
        "off"
    } else {
        "mtp"
    };
    for step in ["original", "relocated"] {
        let base = root.join(step);
        fs::create_dir(&base).unwrap();
        for file in [inventory::Q3_FILE, inventory::PLE_FILE] {
            fs::hard_link(model.with_file_name(file), base.join(file)).unwrap();
        }
        let files = serde_json::from_value(json!({"shard1":base.join(inventory::Q3_FILE),
                                                  "shard2":base.join(inventory::PLE_FILE)}))
        .unwrap();
        let dir = folder(root, &files, 4096);
        let path = dir.join(name);
        let mut local = if step == "original" {
            let bytes = if mode == "off" {
                br#"{"mtp":false}"#.to_vec()
            } else {
                MANUAL.to_vec()
            };
            fs::write(&path, &bytes).unwrap();
            previous = Some((path.clone(), bytes.clone()));
            Some((path.clone(), bytes))
        } else {
            None
        };
        let host = hardware().await.expect("identifiable hardware required");
        prepare(
            &dir,
            &files,
            4096,
            &mut local,
            &CancellationToken::new(),
            ready(Some(host.clone())),
        )
        .await
        .unwrap()
        .expect("eligible profile and verified weights required")
        .publish()
        .unwrap();
        assert_eq!(
            preferences(&fs::read(&path).unwrap(), false).unwrap()["drafting"],
            mode
        );
        if step == "relocated" {
            let (source, _) = previous.as_ref().unwrap();
            assert_reopen_and_context_isolation(root, &files, source, &path, &host).await;
        }
    }
    let (path, bytes) = previous.unwrap();
    assert_eq!(fs::read(path).unwrap(), bytes);
}
