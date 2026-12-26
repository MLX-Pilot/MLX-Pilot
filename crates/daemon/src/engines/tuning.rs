//! Calibrate the pinned Strata executable without loading or compiling a CUDA module.
use super::{
    trial::{Mode, Run, Trace, Trial},
    *,
};
use crate::strata_runtime::{Drafting, CUDA13_ENGINE, RELEASE};

pub(super) const ABI: &str = "strata-profile-v1";

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Tuning {
    pcie_pct: u8,
    spec: u8,
    min_p_pct: u8,
    adapt_fetch: u8,
    w8a8: bool,
    cpu_share_max: u32,
}

fn candidates(adaptive: bool) -> impl Iterator<Item = Profile> {
    let base = Tuning {
        pcie_pct: 55,
        spec: 3,
        min_p_pct: 50,
        adapt_fetch: if adaptive { 2 } else { 0 },
        w8a8: false,
        cpu_share_max: 1024,
    };
    let mtp4 = Tuning {
        spec: 4,
        min_p_pct: 65,
        ..base
    };
    [
        (4096, 1024, base),
        (1024, 1024, base),
        (4096, 1536, base),
        (
            4096,
            1024,
            Tuning {
                pcie_pct: 45,
                ..base
            },
        ),
        (
            4096,
            1024,
            Tuning {
                pcie_pct: 65,
                ..base
            },
        ),
        (
            4096,
            1024,
            Tuning {
                adapt_fetch: 1,
                ..base
            },
        ),
        (
            4096,
            1024,
            Tuning {
                cpu_share_max: 4096,
                ..base
            },
        ),
        (4096, 1024, Tuning { w8a8: true, ..base }),
        (4096, 1024, Tuning { spec: 4, ..base }),
        (4096, 1024, mtp4),
        (4096, 1024, Tuning { w8a8: true, ..mtp4 }),
    ]
    .into_iter()
    .filter(move |(_, _, t)| adaptive || t.adapt_fetch == 0)
    .map(|(prefill, reserve, tuning)| Profile {
        prefill: prefill.to_string(),
        reserve,
        tuning: Some(tuning),
    })
}

pub(super) fn preflight(
    origin: &Path,
    hw: &inventory::Hardware,
    cfg: &Value,
    path: &Path,
) -> Result<()> {
    ensure!(
        cfg!(windows),
        "A calibração requer o Strata CUDA 13 no Windows."
    );
    ensure!(
        cfg["mtp"] != false && cfg["qwen4_mtp_mode"] != "off" && cfg["drafting"] != "dflash2",
        "Selecione o MTP do Q3_K para comparar perfis de execução."
    );
    drafting::check_files(origin, hw, path)?;
    let first = candidates(true).next().unwrap();
    first.tuning.unwrap().configure(&first, &mut cfg.clone())
}

impl Tuning {
    fn flags(&self) -> [(&'static str, String); 3] {
        [
            ("--pcie-frac", format!("0.{}", self.pcie_pct)),
            ("--spec", self.spec.to_string()),
            (
                "--spec-min-p",
                (f64::from(self.min_p_pct) / 100.).to_string(),
            ),
        ]
    }

    pub(super) fn configure(&self, profile: &Profile, cfg: &mut Value) -> Result<()> {
        ensure!(
            profile.tuning.as_ref() == Some(self)
                && candidates(self.adapt_fetch != 0).any(|p| &p == profile),
            "Perfil fora da lista de parâmetros validados."
        );
        let mut copy = bench::profile_with(cfg, &profile.prefill, profile.reserve)?;
        let args = copy["user_args"]
            .as_array_mut()
            .context("Invalid profile")?;
        for (flag, value) in self.flags() {
            ensure!(
                !args.iter().any(|a| a == flag
                    || a.as_str()
                        .is_some_and(|s| s.starts_with(&format!("{flag}=")))),
                "O perfil manual já define {flag}."
            );
            args.extend([json!(flag), json!(value)]);
        }
        ensure!(
            copy["env"].is_null() || copy["env"].is_object(),
            "Ambiente do Control inválido."
        );
        copy["env"]["STRATA_PREFILL_CPU_SHARE_MAX"] = json!(self.cpu_share_max.to_string());
        copy["env"]["STRATA_PF_GEMM_W8A8"] = json!(if self.w8a8 { "1" } else { "0" });
        copy["env"]["STRATA_ADAPT_FETCH"] = json!(self.adapt_fetch.to_string());
        *cfg = copy;
        Ok(())
    }
}

fn check_start(text: &str, profile: Option<&Profile>) -> Result<()> {
    let line = text
        .lines()
        .rev()
        .find(|s| s.contains("engine started:"))
        .context("Sem comando Strata")?;
    let args: Vec<_> = line.split_whitespace().collect();
    let exact = |flag: &str, value: &str| {
        args.iter().filter(|s| **s == flag).count() == 1
            && args.windows(2).any(|a| a == [flag, value])
            && !args.iter().any(|a| a.starts_with(&format!("{flag}=")))
    };
    ensure!(
        line.contains(&format!("components-{RELEASE}"))
            && line.contains(&format!("{CUDA13_ENGINE}-windows-x86_64-cuda-cuda13"))
            && line.contains("trunk40-GSQ-RCO-Q3_K.gguf")
            && line.contains(inventory::PLE_FILE)
            && args.contains(&"--mtp")
            && exact("--kv", "int8")
            && exact("--max-context", "4096")
            && !text.contains("[mlx-engine] loaded"),
        "Executável ou modelo diferente do Strata fixado."
    );
    if let Some(p) = profile {
        let t = p.tuning.context("Parâmetros ausentes")?;
        ensure!(
            exact("--prefill", &p.prefill)
                && exact("--vram-reserve-mib", &p.reserve.to_string())
                && t.flags().iter().all(|(k, v)| exact(k, v)),
            "Parâmetros alterados pelo Control."
        );
        ensure!(
            text.contains(&format!("pcie_frac=0.{},", t.pcie_pct))
                && (if t.adapt_fetch == 0 {
                    !Trace::read(text).adaptive_fetch
                } else {
                    text.contains(&format!(
                        "strata serve: STRATA_ADAPT_FETCH={}:",
                        t.adapt_fetch
                    ))
                })
                && text.contains(&format!(
                    "CPU share is ON by default for prompt chunks up to {} tokens",
                    t.cpu_share_max
                )),
            "Sem confirmação da política de CPU, PCIe e especialistas."
        );
    }
    Ok(())
}

pub(super) fn verify(text: &str, profile: Option<&Profile>, actual: &Value) -> Result<()> {
    check_start(text, profile)?;
    let p = &actual["launch_profile"];
    ensure!(
        actual["context"] == 4096
            && actual["version"] == RELEASE
            && p["parallel"] == 1
            && p["configured_kv"] == "int8"
            && p["configured_ple"] == "q8"
            && p["configured_vision"] == false
            && p["configured_loop"] == false
            && p["variant"] == "GSQ-RCO-Q3_K"
            && actual["drafting_decision"]["effective"] == "mtp"
            && actual["drafting_decision"]["fingerprint"]
                .as_str()
                .is_some_and(|s| s.len() == 64),
        "Era esperado o Q3_K em 4K com MTP, PLE Q8 e KV INT8."
    );
    if let Some(t) = profile.and_then(|p| p.tuning) {
        ensure!(
            text.contains("prefill gemm: W8A8 INT8 Tensor Core path active") == t.w8a8,
            "Uso de W8A8 diferente do perfil."
        );
    }
    Ok(())
}

#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Approval {
    abi: String,
    release: String,
    fingerprint: String,
    resident_gib: Option<f64>,
    full_arena: bool,
    adaptive_fetch: bool,
    min_ram_mib: u64,
    max_vram_mib: Option<u64>,
}

impl Approval {
    pub(super) fn compatible(&self, m: &Manifest) -> bool {
        self.abi == ABI
            && self.release == RELEASE
            && m.context == 4096
            && m.drafting == Drafting::Mtp
            && candidates(self.adaptive_fetch).any(|p| Some(&p) == m.profile.as_ref())
    }

    pub(super) fn validate(&self, m: &Manifest, plan: &inventory::MemoryPlan) -> Result<()> {
        ensure!(
            self.compatible(m) && plan.file_expert_mib == 0,
            "Perfil incompatível ou sem memória."
        );
        ensure!(
            self.within_limits(&inventory::usage(0)),
            "Memória fora dos limites calibrados."
        );
        Ok(())
    }

    pub(super) fn within_limits(&self, usage: &inventory::Usage) -> bool {
        usage.available_mib >= self.min_ram_mib
            && self
                .max_vram_mib
                .is_none_or(|max| usage.vram_mib.is_some_and(|v| v <= max))
    }

    pub(super) fn loaded(&self, profile: &Profile, text: &str, fingerprint: Option<&str>) -> bool {
        if fingerprint != Some(&self.fingerprint) || check_start(text, Some(profile)).is_err() {
            return false;
        }
        let trace = Trace::read(text);
        match (self.resident_gib, trace.resident_gib) {
            (Some(a), Some(b)) => (a - b).abs() <= 1.,
            (None, None) => self.full_arena && trace.full_arena && trace.cache_slots.is_some(),
            _ => false,
        }
    }
}

fn compare(a: &Trial, b: &Trial) -> Result<bench::Comparison> {
    ensure!(
        a.actual["drafting_decision"]["fingerprint"]
            == b.actual["drafting_decision"]["fingerprint"],
        "O modelo ou o equipamento mudou durante a medição."
    );
    campaign::score(a, b)
}

fn stable(previous: &Trial, now: &Trial) -> Result<bool> {
    let repeat = compare(previous, now)?;
    Ok(repeat.changed_answers.is_empty()
        && repeat.unstable_reference.is_empty()
        && !repeat.reasons.iter().any(|s| s == "expert-memory-regime"))
}

impl Run<'_> {
    pub(super) async fn evaluate_profiles(
        &self,
        report: &mut Value,
        hw: &inventory::Hardware,
        info: &inventory::ModelInfo,
        profile_hash: String,
        content: String,
        policy: String,
    ) -> Result<bool> {
        let origin = &self.service.provider.runtime.root;
        let path = self.service.model(&self.spec.model)?;
        report["skipped"] = json!([]);
        let reference = self
            .trial("referencia", Mode::default(), Suite::Probe, 5)
            .await?;
        self.save(report, &reference)?;
        let mut best = (0., 0.);
        let mut winner = None;
        let adaptive = reference.trace.full_arena && reference.trace.adaptive_fetch;
        report["adaptive_fetch_available"] = json!(adaptive);
        for (i, p) in candidates(adaptive).enumerate() {
            let plan = inventory::plan(hw, info, self.context, p.prefill.parse()?, p.reserve);
            if !plan.is_ok_and(|m| m.file_expert_mib == 0) {
                report["skipped"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"profile":p,"reason":"memory"}));
                continue;
            }
            let mode = Mode {
                profile: Some(p),
                ..Mode::default()
            };
            let t = self
                .trial(
                    &format!("perfil-{}", i + 1),
                    mode,
                    Suite::Probe,
                    8 + i as u8 * 4,
                )
                .await?;
            self.save(report, &t)?;
            let score = compare(&reference, &t)?;
            let rank = (score.total_speedup, score.speedup);
            if score.eligible && rank > best {
                best = rank;
                winner = Some(t.mode.clone());
            }
            report["comparisons"]
                .as_array_mut()
                .unwrap()
                .push(json!({"base":reference.name,"candidate":t.name,"score":score}));
        }
        let Some(mode) = winner else {
            self.event(
                100,
                "Finalizado",
                "Nenhum perfil passou na triagem.",
                json!({}),
            )?;
            return Ok(false);
        };
        let mut trials = Vec::new();
        for (name, candidate, pct) in [
            ("A1", false, 53),
            ("B1", true, 64),
            ("B2", true, 75),
            ("A2", false, 86),
        ] {
            let arm = if candidate {
                mode.clone()
            } else {
                Mode::default()
            };
            let t = self.trial(name, arm, Suite::Runtime, pct).await?;
            self.save(report, &t)?;
            trials.push(t);
        }
        let stable_a = stable(&trials[0], &trials[3])?;
        let stable_b = stable(&trials[1], &trials[2])?;
        let mut eligible = true;
        for (a, b) in [(0, 1), (3, 2)] {
            let mut score = compare(&trials[a], &trials[b])?;
            if !stable_a {
                score.reasons.push("unstable-reference".into());
            }
            if !stable_b {
                score.reasons.push("unstable-candidate".into());
            }
            score.eligible = score.reasons.is_empty();
            eligible &= score.eligible;
            report["comparisons"]
                .as_array_mut()
                .unwrap()
                .push(json!({"base":trials[a].name,"candidate":trials[b].name,"score":score}));
        }
        let candidate = &trials[1];
        let runtime = Approval {
            abi: ABI.into(),
            release: RELEASE.into(),
            fingerprint: serde_json::from_value(
                candidate.actual["drafting_decision"]["fingerprint"].clone(),
            )?,
            resident_gib: candidate.trace.resident_gib,
            full_arena: candidate.trace.full_arena,
            adaptive_fetch: candidate.trace.adaptive_fetch,
            min_ram_mib: self.spec.min_ram_mib.unwrap_or(1024),
            max_vram_mib: self.spec.max_vram_mib,
        };
        let m = Manifest {
            model: self.spec.model.clone(),
            device: check_hardware(hw)?.to_owned(),
            content,
            executor: Executor::Official { runtime },
            profile_hash,
            policy,
            drafting: Drafting::Mtp,
            profile: mode.profile,
            run: self.ctx.job_id.clone(),
            context: self.context,
        };
        report["plan"] = json!({"manifest":m,"fallback":"native"});
        if eligible {
            validate(origin, &path, &m, self.token.clone()).await?;
            report["seal"] = json!(store::seal(&m)?);
        }
        self.event(
            100,
            "Finalizado",
            if eligible {
                "Perfil recomendado. Aguardando aplicação manual."
            } else {
                "Sem ganho confirmado. Perfil original preservado."
            },
            json!({}),
        )?;
        Ok(eligible)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Profile, Approval, String) {
        let profile = candidates(true).next().unwrap();
        let approval = Approval {
            abi: ABI.into(),
            release: RELEASE.into(),
            fingerprint: "a".repeat(64),
            resident_gib: None,
            full_arena: true,
            adaptive_fetch: true,
            min_ram_mib: 1024,
            max_vram_mib: None,
        };
        let log = format!("engine started: components-{RELEASE}/shapes/q4_lite/engine/{CUDA13_ENGINE}-windows-x86_64-cuda-cuda13/strata.exe --native trunk40-GSQ-RCO-Q3_K.gguf --ple-gguf {} --max-context 4096 --kv int8 --mtp mtp-rt-blk40 --prefill 4096 --vram-reserve-mib 1024 --pcie-frac 0.55 --spec 3 --spec-min-p 0.5\n\
            strata generate: expert arena: cudaHostRegister PORTABLE ok\n\
            strata generate: expert cache 4321 slots, 5 GiB\n\
            prefill: the CPU share is ON by default for prompt chunks up to 1024 tokens\n\
            strata serve: CpuMoeMissPool: active (pcie_frac=0.55, calib=off)\n\
            strata serve: STRATA_ADAPT_FETCH=2: active", inventory::PLE_FILE);
        (profile, approval, log)
    }

    #[test]
    fn only_known_profiles_reach_the_private_session() -> Result<()> {
        let saved = json!({"user_args":["--prefill","1024","--vram-reserve-mib","1024"],
            "env":{"OTHER":"preserved"},"mtp":true,"drafting":"mtp"});
        let mut seen = Vec::new();
        for p in candidates(true).chain(candidates(false)) {
            let launch = Launch {
                profile: Some(p.clone()),
                executable: None,
                module: None,
                audit: false,
                benchmark: true,
            };
            let mut cfg = saved.clone();
            launch.configure(&mut cfg)?;
            assert_eq!(cfg, saved);
            launch.prepare_session(&mut cfg)?;
            assert_eq!(cfg["env"]["OTHER"], "preserved");
            assert!(cfg.get("exe").is_none());
            assert_eq!(cfg["user_args"][1], p.prefill);
            assert_eq!(cfg["user_args"][3], p.reserve.to_string());
            assert_eq!(cfg["user_args"][10], "--conversation-cache-mib");
            assert_eq!(cfg["user_args"][11], "0");
            assert!(!seen.contains(&cfg));
            seen.push(cfg);
        }
        let (mut p, _, _) = fixture();
        for arg in ["--pcie-frac=0.1", "--spec", "--spec-min-p"] {
            let mut cfg = json!({"user_args":[arg,"1"]});
            let original = cfg.clone();
            assert!(p.tuning.unwrap().configure(&p, &mut cfg).is_err());
            assert_eq!(cfg, original);
        }
        p.tuning.as_mut().unwrap().spec = 9;
        assert!(p.tuning.unwrap().configure(&p, &mut saved.clone()).is_err());
        Ok(())
    }

    #[test]
    fn selection_checks_executor_memory_fingerprint_and_actual_arguments() {
        let (p, a, log) = fixture();
        let key = Some(a.fingerprint.as_str());
        assert!(a.loaded(&p, &log, key));
        assert!(!a.loaded(&p, &log, None));
        for bad in [
            log.replace("0.55", "0.65"),
            log.replace("--spec 3", "--spec 4"),
            log.replace("ADAPT_FETCH=2", "ADAPT_FETCH=1"),
            log.replace("0.5\n", "0.5 --spec 3\n"),
            log.replace("PORTABLE ok", "failed"),
            log.replace(RELEASE, "latest"),
            log.replace("4096", "40960"),
            log.replace("1024 tokens", "4096 tokens"),
        ] {
            assert!(!a.loaded(&p, &bad, key), "{bad}");
        }
    }

    #[test]
    fn resident_memory_skips_fetch_and_rechecks_headroom() {
        let (_, mut a, log) = fixture();
        let profiles: Vec<_> = candidates(false).collect();
        assert_eq!(profiles.len() + 1, candidates(true).count());
        assert!(profiles.iter().all(|p| p.tuning.unwrap().adapt_fetch == 0));
        let resident = log.replace("expert arena: cudaHostRegister PORTABLE ok",
            "resident RAM mode: 7.36 GiB of experts in RAM (page-locked), 4265 in the GPU cache")
            .replace("STRATA_ADAPT_FETCH=2: active", "STRATA_ADAPT_FETCH is off (the resident RAM mode)");
        a.resident_gib = Some(7.36);
        a.full_arena = false;
        a.adaptive_fetch = false;
        let key = Some(a.fingerprint.as_str());
        assert!(a.loaded(&profiles[0], &resident, key));
        assert!(!a.loaded(&profiles[0], &log, key));
        assert!(!a.loaded(&profiles[0], &resident.replace("7.36", "5.32"), key));
        let mut sample = inventory::Usage {
            rss_mib: 0,
            available_mib: 1024,
            vram_mib: Some(11000),
        };
        a.max_vram_mib = Some(11000);
        assert!(a.within_limits(&sample));
        sample.available_mib = 1023;
        assert!(!a.within_limits(&sample));
        sample.available_mib = 1024;
        sample.vram_mib = None;
        assert!(!a.within_limits(&sample));
    }

    #[cfg(windows)]
    #[test]
    fn manual_runtime_selection_requires_compatible_seal_and_restores() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let (p, runtime, _) = fixture();
        let mut m = Manifest {
            model: "q3".into(),
            device: "gpu".into(),
            content: "weights".into(),
            executor: Executor::Official { runtime },
            profile_hash: "profile".into(),
            policy: "policy".into(),
            drafting: Drafting::Mtp,
            profile: Some(p),
            run: "run".into(),
            context: 4096,
        };
        let record = |m: &Manifest| {
            store::record(
                root,
                "run",
                "q3",
                "recommended",
                &json!({"seal":store::seal(m)?}),
            )
        };
        record(&m)?;
        assert!(matches!(
            store::load(root, "run", "q3")?.executor,
            Executor::Official { .. }
        ));
        assert_eq!(store::binding(root, "q3")?, (0, None, None));
        store::switch(root, "q3", 0, Some("run"), false)?;
        store::switch(root, "q3", 1, None, true)?;
        assert_eq!(store::binding(root, "q3")?, (2, None, None));
        m.context = 8192;
        record(&m)?;
        assert!(store::load(root, "run", "q3").is_err());
        m.context = 4096;
        if let Executor::Official { runtime } = &mut m.executor {
            runtime.release = "old".into();
        }
        record(&m)?;
        assert!(store::load(root, "run", "q3").is_err());
        Ok(())
    }
}
