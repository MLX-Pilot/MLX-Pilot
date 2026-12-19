use super::*;

fn sample(driver: &str, free_mib: u64) -> Hardware {
    let gpu = mlx_hardware_fit::GpuInfo {
        name: "Test CUDA".into(),
        vram_gb: 12.0,
        index: 0,
        backend: "cuda".into(),
        compute_capability: Some("12.0".into()),
        bandwidth_gb_s: None,
    };
    let profile = HardwareProfile {
        platform: "windows".into(),
        cpu_name: "test".into(),
        cpu_cores: 6,
        ram_gb: 32.0,
        available_ram_gb: free_mib as f64 / 1024.0,
        gpus: vec![gpu],
        gpu_count: 1,
        total_vram_gb: 12.0,
        primary_backend: "cuda".into(),
        is_cpu_only: false,
        detected_at: free_mib.to_string(),
    };
    snapshot(
        profile,
        Some(Cuda {
            uuid: "test-only".into(),
            driver: driver.into(),
            free_mib,
            dxgi_mib: Some(9600),
            pcie_gen: None,
            pcie_width: Some(16),
        }),
        Some(20 * 1024),
    )
}

#[test]
fn fingerprint_ignores_available_memory_and_rejects_driver_changes() {
    let a = sample("one", 9500);
    assert!(a.device_key.is_some());
    assert_eq!(a.device_key, sample("one", 6000).device_key);
    assert_ne!(a.device_key, sample("two", 9500).device_key);
    assert!(snapshot(a.profile, None, None).device_key.is_none());
}

#[test]
fn file_identity_is_framed_cancelable_and_install_path_independent() {
    let temp = tempfile::tempdir().unwrap();
    // macOS may expose its temporary folder through the /var symlink.
    let root = temp.path().canonicalize().unwrap();
    let paths = ["one", "two", "three"].map(|name| root.join(name));
    for (p, s) in paths.iter().zip(["ab", "c", "ab"]) {
        std::fs::write(p, s).unwrap();
    }
    let cancel = CancellationToken::new();
    let h = integrity(&paths[..2], &cancel).unwrap();
    assert_eq!(
        h,
        integrity(&[paths[2].clone(), paths[1].clone()], &cancel).unwrap()
    );
    std::fs::write(&paths[0], "a").unwrap();
    std::fs::write(&paths[1], "bc").unwrap();
    assert_ne!(h, integrity(&paths[..2], &cancel).unwrap());
    let before = integrity(&paths[..1], &cancel).unwrap();
    std::fs::write(&paths[0], "x").unwrap();
    assert_ne!(integrity(&paths[..1], &cancel).unwrap(), before);
    let wrong = root.join(PLE_FILE);
    std::fs::write(&wrong, "corrupt").unwrap();
    assert!(integrity(&[wrong], &cancel).is_err());
    cancel.cancel();
    assert!(integrity(&paths, &cancel).is_err());
}

#[test]
fn optional_real_headers_and_placement() {
    let Some(path) = std::env::var_os("MLX_TEST_Q3_GGUF") else {
        return;
    };
    let model = inspect(Path::new(&path)).unwrap();
    assert_eq!(model.layouts.len(), 8);
    assert_eq!(model.q3_layers.len(), 17);
    assert_eq!(model.expert_bytes, 12_635_340_800);
    if let Some(data) = Path::new(&path).ancestors().nth(3) {
        let strata = data.join("strata/data");
        if strata.exists() {
            let files = [
                PathBuf::from(&path),
                strata.join("models/qwen4-35b-a3b/prepared/GSQ-RCO-Q3_K/trunk40-GSQ-RCO-Q3_K.gguf"),
                strata.join("packs/qwen4-35b-a3b-gsq-rco-q3_k/native_experts.txt"),
            ];
            gguf::verify_prepared(&files).unwrap();
            let temp = tempfile::tempdir().unwrap();
            let wrong = temp.path().join("native_experts.txt");
            std::fs::write(
                &wrong,
                std::fs::read_to_string(&files[2])
                    .unwrap()
                    .replacen("0 42 11", "0 42 10", 1),
            )
            .unwrap();
            assert!(gguf::verify_prepared(&[files[0].clone(), files[1].clone(), wrong]).is_err());
        }
    }
    let mut hw = sample("one", 10_000);
    let base = plan(&hw, &model, 4096, 1024, 1024).unwrap();
    assert!(base.ram_expert_mib > 0 && base.file_expert_mib > 0);
    assert!(base.gpu_expert_mib < 9600 - 1024);
    let reserved = plan(&hw, &model, 4096, 1024, 1536).unwrap();
    assert!(reserved.gpu_slots_estimate < base.gpu_slots_estimate);
    hw.commit_free_mib = Some(1024);
    assert!(plan(&hw, &model, 4096, 1024, 1024).is_err());
}

#[cfg(windows)]
#[tokio::test]
async fn optional_live_telemetry() {
    if std::env::var_os("MLX_TEST_Q3_GGUF").is_none() {
        return;
    }
    let hw = hardware().await.unwrap();
    let mark = usage(std::process::id());
    assert!(hw.device_key.is_some() && hw.commit_free_mib.is_some());
    assert!(hw.dxgi_available_mib.is_some() && hw.free_vram_mib.is_some());
    assert!(mark.vram_mib.is_some() && mark.rss_mib > 0 && mark.available_mib > 0);
    eprintln!("{hw:?} {mark:?}");
}
