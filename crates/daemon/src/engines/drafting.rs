//! Measured drafting is a policy for the stock Strata runtime, never an executable.
use super::{
    trial::{Mode, Run, Trial},
    *,
};
use crate::strata_runtime::{manual_profile, Drafting};
use rusqlite::{params, OptionalExtension};

pub(super) fn preflight(
    origin: &Path,
    hw: &inventory::Hardware,
    profile: &Value,
    model: &Path,
) -> Result<()> {
    ensure!(
        !manual_profile(profile),
        "O perfil manual de 8K tem prioridade. A calibração não o altera."
    );
    check_files(origin, hw, model)
}

pub(super) fn check_files(origin: &Path, hw: &inventory::Hardware, model: &Path) -> Result<()> {
    let gpus = &hw.profile.gpus;
    ensure!(
        gpus.len() == 1
            && matches!(
                gpus[0].backend.to_ascii_lowercase().as_str(),
                "cuda" | "metal"
            ),
        "O teste requer uma GPU CUDA ou Metal identificável pelo Strata."
    );
    let family = origin.join("data/models/qwen4-35b-a3b");
    let catalog = model.parent().context("Diretório do Q3_K ausente")?;
    // Control reuses a trunk prepared beside imported weights before trying its own directory.
    let trunk = "trunk40-GSQ-RCO-Q3_K.gguf";
    let prepared = if catalog.join(trunk).is_file() {
        catalog.to_owned()
    } else {
        family.join("prepared/GSQ-RCO-Q3_K")
    };
    ensure!(
        prepared.join(trunk).is_file()
            && origin
                .join(format!(
                    "control-{}/strata.py",
                    crate::strata_runtime::RELEASE
                ))
                .is_file(),
        "Prepare o Q3_K no Strata antes de medir."
    );
    if gpus[0].backend.eq_ignore_ascii_case("cuda") {
        let rt = catalog.join("mtp-rt-blk40");
        let rt = if rt.join("dense.bin").is_file() {
            rt
        } else {
            prepared.join("mtp-rt-blk40")
        };
        ensure!(
            ["dense.bin", "dense.txt", "experts.bin", "experts.txt"]
                .iter()
                .all(|name| rt
                    .join(name)
                    .metadata()
                    .is_ok_and(|m| m.is_file() && m.len() > 0)),
            "Prepare o MTP do Q3_K para CUDA no Strata antes de medir."
        );
        return Ok(());
    }

    // Control 0.1.82 uses a converted sidecar on Metal, even for GSQ-RCO.
    // Match qwen4_gguf_metal_mtp's search order to avoid fetching a missing draft.
    let source = [prepared.as_path(), catalog, family.as_path()]
        .iter()
        .map(|d| d.join("Qwen4-35B-A3B-MTP.strata"))
        .find(|p| {
            p.metadata()
                .is_ok_and(|m| m.is_file() && m.len() == 375_226_368)
        })
        .context("Instale o Qwen4-35B-A3B-MTP.strata do Metal antes de medir.")?
        .canonicalize()?;
    let mtp = prepared.join("mtp");
    let marker = mtp.join("mtp-source.txt");
    let output = mtp.join("mtp-q2_0.gguf").metadata().ok();
    let expected = source.as_os_str().as_encoded_bytes();
    let modified = source.metadata()?.modified()?;
    ensure!(
        mtp.join("rt").is_dir()
            && output.is_some_and(|m| m.is_file() && m.len() > 0 && m.modified().is_ok_and(|t| t >= modified))
            && marker.metadata().is_ok_and(|m| m.is_file() && m.len() == expected.len() as u64)
            && fs::read(marker)? == expected,
        "Prepare novamente o MTP do Q3_K no Strata Metal. A conversão está ausente ou desatualizada."
    );
    Ok(())
}

pub(super) fn binding(root: &Path, model: &str) -> Result<(i64, Option<String>)> {
    if !root.join("engines.sqlite").is_file() {
        return Ok((0, None));
    }
    Ok(store::open(root)?
        .query_row(
            "SELECT revision,active FROM drafting WHERE model=?",
            [model],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .unwrap_or_default())
}

// Cold path only. An absent, busy or old database must not prevent ordinary inference.
pub(crate) fn calibrated(strata: &Path, key: &str) -> Option<Drafting> {
    let path = root_for(strata).join("engines.sqlite");
    if !path.is_file() {
        return None;
    }
    let db =
        rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .ok()?;
    db.busy_timeout(Duration::from_millis(100)).ok()?;
    let mode:String=db.query_row("SELECT d.mode FROM drafting d JOIN runs r ON d.active=r.id AND d.model=r.model WHERE d.fingerprint=? AND r.state='recommended'",[key],|r|r.get(0)).ok()?;
    match mode.as_str() {
        "mtp" => Some(Drafting::Mtp),
        "dflash2" => Some(Drafting::Dflash2),
        _ => None,
    }
}

fn update(
    root: &Path,
    model: &str,
    id: Option<&str>,
    revision: i64,
    profile_hash: &str,
) -> Result<Value> {
    let mut db = store::open(root)?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let mut key = None;
    let mut mode = None;
    if let Some(id) = id {
        let data: String = tx.query_row(
            "SELECT data FROM runs WHERE id=? AND model=? AND state='recommended'",
            params![id, model],
            |r| r.get(0),
        )?;
        let r: Value = serde_json::from_str(&data)?;
        let fp = r["drafting"]["fingerprint"]
            .as_str()
            .context("Identificação de hardware ausente")?;
        let name = r["drafting"]["winner"].as_str().context("Sem vencedor")?;
        ensure!(
            r["spec"]["suite"] == "drafting"
                && r["abi"] == "strata-drafting-v1"
                && r["profile_hash"] == profile_hash
                && fp.len() == 64
                && fp.bytes().all(|c| c.is_ascii_hexdigit())
                && matches!(name, "mtp" | "dflash2")
                && r["comparisons"].as_array().is_some_and(|c| c
                    .iter()
                    .any(|x| x["candidate"] == name && x["score"]["eligible"] == true)),
            "A comparação não se aplica ao perfil atual."
        );
        key = Some(fp.to_owned());
        mode = Some(name.to_owned());
    }
    tx.execute(
        "INSERT OR IGNORE INTO drafting(model,revision) VALUES(?,0)",
        [model],
    )?;
    let n=tx.execute("UPDATE drafting SET active=?1,fingerprint=?2,mode=?3,revision=revision+1 WHERE model=?4 AND revision=?5 AND active IS NOT ?1",params![id,key,mode,model,revision])?;
    ensure!(n == 1, "A preferência mudou. Atualize a página.");
    tx.commit()?;
    Ok(json!({"active":id,"revision":revision+1}))
}

impl Service {
    pub(super) async fn set_drafting(
        &self,
        model: &str,
        id: Option<&str>,
        revision: i64,
    ) -> Result<Value> {
        let _guard = self.provider.runtime.reserve().await?;
        let _file = store::lock(&self.root)?;
        let mut hash = String::new();
        if id.is_some() {
            ensure!(
                store::binding(&self.root, model)?.1.is_none(),
                "Restaure o motor padrão antes de aplicar o drafting."
            );
            let (p, h) = current_profile(&self.provider.runtime.root, &self.model(model)?, 8192)?;
            ensure!(!manual_profile(&p), "O perfil manual de 8K tem prioridade.");
            hash = h;
        }
        update(&self.root, model, id, revision, &hash)
    }
}

fn verify(t: &Trial, requested: Drafting) -> Result<&str> {
    let d = &t.actual["drafting_decision"];
    let p = &t.actual["launch_profile"];
    ensure!(
        t.actual["context"] == 8192
            && t.actual["version"] == crate::strata_runtime::RELEASE
            && p["parallel"] == 1
            && p["configured_kv"] == "int8"
            && p["configured_vision"] == false
            && p["family"] == "qwen4-35b-a3b"
            && p["variant"] == "GSQ-RCO-Q3_K"
            && p["configured_ple"] == "q8"
            && p["configured_loop"] == false
            && d["dflash2_candidate"].is_boolean()
            && d["mode"] == requested.name()
            && d["effective"] == requested.name()
            && d["engine_generation"].as_u64().is_some_and(|g| g > 0),
        "Condições de drafting não confirmadas pelo Control"
    );
    d["fingerprint"]
        .as_str()
        .filter(|fp| fp.len() == 64 && fp.bytes().all(|b| b.is_ascii_hexdigit()))
        .context("Não foi possível identificar o dispositivo, driver e modelo")
}

impl Run<'_> {
    pub(super) async fn evaluate_drafting(&self, report: &mut Value) -> Result<bool> {
        let origin = &self.service.provider.runtime.root;
        let path = self.service.model(&self.spec.model)?;
        self.event(
            1,
            "Drafting",
            "Verificando perfil de 8K e arquivos locais",
            json!({}),
        )?;
        let hw = inventory::hardware().await.map_err(anyhow::Error::msg)?;
        let (profile, hash) = current_profile(origin, &path, self.context)?;
        preflight(origin, &hw, &profile, &path)?;
        report["hardware"] = json!(hw);
        report["profile_hash"] = json!(hash);
        report["model_info"] = json!(inventory::inspect(&path).map_err(anyhow::Error::msg)?);
        let mode = |d| Mode {
            drafting: Some(d),
            ..Mode::default()
        };
        let off = self
            .trial("off", mode(Drafting::Off), Suite::Drafting, 5)
            .await?;
        self.save(report, &off)?;
        let key = verify(&off, Drafting::Off)?;
        let dflash = off.actual["drafting_decision"]["dflash2_candidate"] == true;
        report["drafting"] =
            json!({"fingerprint":key,"dflash2_candidate":dflash,"context":self.context});
        let mut best = (0., 0.);
        let mut winner = None;
        for (d, pct) in [(Drafting::Mtp, 38), (Drafting::Dflash2, 68)] {
            if d == Drafting::Dflash2 && !dflash {
                continue;
            }
            let t = self.trial(d.name(), mode(d), Suite::Drafting, pct).await?;
            self.save(report, &t)?;
            ensure!(
                verify(&t, d)? == key
                    && t.actual["model_id"] == off.actual["model_id"]
                    && t.actual["drafting_decision"]["dflash2_candidate"] == dflash
                    && t.actual["launch_profile"]["configured_ple"]
                        == off.actual["launch_profile"]["configured_ple"],
                "O modelo, o hardware ou os arquivos mudaram entre as medições."
            );
            let mut score = bench::compare_drafting(&off.samples, &t.samples)?;
            if hw.profile.gpus[0].backend.eq_ignore_ascii_case("cuda") {
                campaign::check_memory(&off, &t, &mut score);
            }
            let rank = (score.total_speedup, score.speedup);
            if score.eligible && rank > best {
                best = rank;
                winner = Some(d);
            }
            report["comparisons"]
                .as_array_mut()
                .unwrap()
                .push(json!({"base":"off","candidate":d,"score":score}));
        }
        ensure!(
            current_profile(origin, &path, self.context)?.1 == hash,
            "O perfil mudou durante a medição."
        );
        report["drafting"]["winner"] = json!(winner);
        self.event(
            100,
            "Drafting",
            if winner.is_some() {
                "Modo recomendado. Aguardando aplicação manual."
            } else {
                "Sem ganho comprovado. Configuração original preservada."
            },
            report["drafting"].clone(),
        )?;
        Ok(winner.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preflight_checks_the_prepared_drafter_for_each_backend() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let origin = dir.path();
        let model = origin.join("catalog").join(inventory::Q3_FILE);
        let family = origin.join("data/models/qwen4-35b-a3b");
        let prepared = family.join("prepared/GSQ-RCO-Q3_K");
        let control = origin.join(format!("control-{}", crate::strata_runtime::RELEASE));
        fs::create_dir(&control)?;
        fs::write(control.join("strata.py"), "control")?;
        let rt = prepared.join("mtp-rt-blk40");
        fs::create_dir_all(&rt)?;
        fs::write(prepared.join("trunk40-GSQ-RCO-Q3_K.gguf"), "trunk")?;
        let mut hw: inventory::Hardware = serde_json::from_value(json!({
            "arch":"x86_64", "cpu_threads":12, "simd":[],
            "profile":{
                "platform":"windows", "cpu_name":"CPU", "cpu_cores":6,
                "ram_gb":32, "available_ram_gb":16, "gpu_count":1, "total_vram_gb":12,
                "primary_backend":"cuda", "is_cpu_only":false, "detected_at":"now",
                "gpus":[{"index":0,"name":"GPU","backend":"cuda","vram_gb":12}]
            }
        }))?;
        for name in ["experts.bin", "dense.txt", "experts.txt"] {
            fs::write(rt.join(name), "weights")?;
        }
        assert!(preflight(origin, &hw, &json!({}), &model).is_err());
        fs::write(rt.join("dense.bin"), "weights")?;
        preflight(origin, &hw, &json!({}), &model)?;
        assert!(preflight(origin, &hw, &json!({"mtp":true}), &model).is_err());

        hw.profile.gpus[0].backend = "metal".into();
        let mtp = prepared.join("mtp");
        fs::create_dir_all(mtp.join("rt"))?;
        let source = family.join("Qwen4-35B-A3B-MTP.strata");
        fs::write(&source, "truncated")?;
        assert!(preflight(origin, &hw, &json!({}), &model).is_err());
        fs::File::create(&source)?.set_len(375_226_368)?;
        fs::write(mtp.join("mtp-q2_0.gguf"), "converted")?;
        let marker = mtp.join("mtp-source.txt");
        fs::write(&marker, "different")?;
        assert!(preflight(origin, &hw, &json!({}), &model).is_err());
        fs::write(
            &marker,
            source.canonicalize()?.as_os_str().as_encoded_bytes(),
        )?;
        preflight(origin, &hw, &json!({}), &model)?;
        Ok(())
    }

    #[test]
    fn explicit_policy_is_reversible_and_bound_to_measured_identity() -> Result<()> {
        let t = tempfile::tempdir()?;
        let strata = t.path().join("strata");
        let root = root_for(&strata);
        let fp = "a".repeat(64);
        let model = "strata::q3";
        let data = json!({"spec":{"suite":"drafting"},"abi":"strata-drafting-v1","profile_hash":"hash","drafting":{"fingerprint":fp,"winner":"mtp"},"comparisons":[{"candidate":"mtp","score":{"eligible":true}}]});
        assert_eq!(calibrated(&strata, &fp), None);
        assert!(!root.exists());
        store::record(&root, "a", model, "no_gain", &data)?;
        assert!(update(&root, model, Some("a"), 0, "hash").is_err());
        store::record(&root, "b", model, "recommended", &data)?;
        assert_eq!(calibrated(&strata, &fp), None);
        assert!(update(&root, model, Some("b"), 0, "stale").is_err());
        update(&root, model, Some("b"), 0, "hash")?;
        assert_eq!(binding(&root, model)?, (1, Some("b".into())));
        assert_eq!(calibrated(&strata, &fp), Some(Drafting::Mtp));
        assert_eq!(calibrated(&strata, &"b".repeat(64)), None);
        assert!(update(&root, model, None, 0, "").is_err());
        update(&root, model, None, 1, "")?;
        assert_eq!(calibrated(&strata, &fp), None);
        Ok(())
    }
}
