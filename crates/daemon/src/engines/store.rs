//! Local immutable objects, crash-safe run ledger and explicit profile overlays.
use super::*;
use rusqlite::{params, Connection, OptionalExtension};
#[cfg(test)]
#[path = "store_tests.rs"]
mod storage_tests;

pub(super) fn open(root: &Path) -> Result<Connection> {
    fs::create_dir_all(root)?;
    let db = crate::jobs::open_sqlite(&root.join("engines.sqlite"))?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS modules(key TEXT PRIMARY KEY, seal BLOB NOT NULL);
        CREATE TABLE IF NOT EXISTS runs(
        id TEXT PRIMARY KEY, model TEXT NOT NULL, started TEXT NOT NULL, state TEXT NOT NULL, data TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS drafting(
        model TEXT PRIMARY KEY, revision INTEGER NOT NULL, active TEXT REFERENCES runs(id), fingerprint TEXT UNIQUE, mode TEXT);
        CREATE TABLE IF NOT EXISTS binding(
        model TEXT PRIMARY KEY, revision INTEGER NOT NULL, active TEXT REFERENCES runs(id), previous TEXT REFERENCES runs(id));
        CREATE TABLE IF NOT EXISTS changes(
        model TEXT NOT NULL, revision INTEGER NOT NULL, updated TEXT NOT NULL,
        prior TEXT, active TEXT, restored INTEGER NOT NULL, PRIMARY KEY(model,revision));")?;
    Ok(db)
}

pub(super) fn record(root: &Path, id: &str, model: &str, state: &str, data: &Value) -> Result<()> {
    open(root)?.execute(
        "INSERT INTO runs VALUES (?1,?2,datetime('now'),?3,?4)
        ON CONFLICT(id) DO UPDATE SET state=excluded.state,data=excluded.data",
        params![id, model, state, serde_json::to_string(data)?],
    )?;
    Ok(())
}

pub(super) fn history(root: &Path) -> Result<Value> {
    if !root.join("engines.sqlite").is_file() {
        return Ok(json!([]));
    }
    let db = open(root)?;
    if let Ok(_lock) = lock(root) {
        db.execute(
            "UPDATE runs SET state='interrupted' WHERE state='running'",
            [],
        )?;
    }
    let mut stmt =
        db.prepare("SELECT id,model,started,state,data FROM runs ORDER BY rowid DESC LIMIT 40")?;
    let mut rows = stmt.query([])?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let mut data: Value = serde_json::from_str(&row.get::<_, String>(4)?)?;
        if let Some(map) = data.as_object_mut() {
            map.remove("seal");
        }
        data["id"] = row.get::<_, String>(0)?.into();
        data["model"] = row.get::<_, String>(1)?.into();
        data["started"] = row.get::<_, String>(2)?.into();
        data["state"] = row.get::<_, String>(3)?.into();
        out.push(data);
    }
    Ok(Value::Array(out))
}

pub(super) fn quarantine(root: &Path, id: &str) -> Result<()> {
    open(root)?.execute(
        "UPDATE runs SET state='quarantined' WHERE id=? AND state='recommended'",
        [id],
    )?;
    Ok(())
}

pub(super) fn binding(root: &Path, model: &str) -> Result<(i64, Option<String>, Option<String>)> {
    if !root.join("engines.sqlite").exists() {
        return Ok((0, None, None));
    }
    Ok(open(root)?
        .query_row(
            "SELECT revision,active,previous FROM binding WHERE model=?",
            [model],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?
        .unwrap_or_default())
}

pub(super) fn switch(
    root: &Path,
    model: &str,
    expected: i64,
    next: Option<&str>,
    restore: bool,
) -> Result<()> {
    let mut db = open(root)?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    tx.execute(
        "INSERT OR IGNORE INTO binding(model,revision) VALUES(?,0)",
        [model],
    )?;
    tx.execute("INSERT INTO changes SELECT model,revision+1,datetime('now'),active,?1,?2 FROM binding WHERE model=?3 AND revision=?4",
        params![next, restore, model, expected])?;
    let changed=tx.execute("UPDATE binding SET revision=revision+1,previous=CASE WHEN ?1 THEN NULL ELSE active END,active=?2
        WHERE model=?3 AND revision=?4 AND (active IS NOT ?2) AND
        (?2 IS NULL OR EXISTS(SELECT 1 FROM runs WHERE id=?2 AND model=?3 AND state='recommended'))",
        params![restore,next,model,expected])?;
    ensure!(changed == 1, "A configuração mudou. Atualize a página.");
    tx.commit()?;
    Ok(())
}

pub(super) fn lock(root: &Path) -> Result<fs::File> {
    fs::create_dir_all(root)?;
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join("build.lock"))?;
    fs2::FileExt::try_lock_exclusive(&file).context("Outra construção está em andamento")?;
    Ok(file)
}

pub(super) fn object(root: &Path, digest: &str) -> Result<PathBuf> {
    ensure!(
        digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid object hash"
    );
    let path = root.join("objects").join(format!("{digest}.cubin"));
    ensure!(
        path.canonicalize()?
            == root
                .canonicalize()?
                .join("objects")
                .join(path.file_name().unwrap()),
        "Invalid object location"
    );
    Ok(path)
}

pub(super) fn commit(root: &Path, data: &[u8]) -> Result<String> {
    compiler::check_cubin(data)?;
    let digest = compiler::hash(data);
    let dir = root.join("objects");
    fs::create_dir_all(&dir)?;
    ensure!(
        dir.canonicalize()? == root.canonicalize()?.join("objects"),
        "Invalid object directory"
    );
    let final_path = dir.join(format!("{digest}.cubin"));
    if !final_path.exists() {
        let mut file = tempfile::NamedTempFile::new_in(&dir)?;
        std::io::Write::write_all(&mut file, data)?;
        file.as_file().sync_all()?;
        file.persist_noclobber(&final_path)?;
    }
    ensure!(
        fs::read(object(root, &digest)?)? == data,
        "Artefato do cache corrompido"
    );
    Ok(digest)
}

pub(super) fn open_module(root: &Path, digest: &str) -> Result<(PathBuf, fs::File)> {
    let path = object(root, digest)?;
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(1);
    }
    let mut file = options.open(&path)?;
    let mut bytes = Vec::new();
    use std::io::Read;
    (&mut file)
        .take((compiler::MAX_CUBIN + 1) as u64)
        .read_to_end(&mut bytes)?;
    compiler::check_cubin(&bytes)?;
    ensure!(compiler::hash(&bytes) == digest, "Hash do módulo inválido");
    Ok((path, file))
}

// DPAPI binds the approved manifest to the current Windows user. Never trust a portable DB alone.
#[cfg(windows)]
fn protect(bytes: &[u8], decode: bool) -> Result<Vec<u8>> {
    use windows::{
        core::PCWSTR,
        Win32::{
            Foundation::{LocalFree, HLOCAL},
            Security::Cryptography::{
                CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
            },
        },
    };
    ensure!(bytes.len() <= 64 * 1024, "Oversized seal");
    let blob = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // DPAPI allocates this blob with LocalAlloc and does not retain the input.
    unsafe {
        if decode {
            CryptUnprotectData(
                &blob,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )?;
        } else {
            CryptProtectData(
                &blob,
                PCWSTR::null(),
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )?;
        }
        let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(HLOCAL(out.pbData.cast()));
        Ok(result)
    }
}
#[cfg(not(windows))]
fn protect(_: &[u8], _: bool) -> Result<Vec<u8>> {
    bail!("Sem suporte a artefatos CUDA neste sistema")
}

pub(super) fn seal(manifest: &Manifest) -> Result<Vec<u8>> {
    protect(&serde_json::to_vec(manifest)?, false)
}

pub(super) fn cached(root: &Path, key: &str) -> Result<Option<(String, usize)>> {
    let blob: Option<Vec<u8>> = open(root)?
        .query_row("SELECT seal FROM modules WHERE key=?", [key], |row| {
            row.get(0)
        })
        .optional()?;
    let Some(bytes) = blob.and_then(|v| protect(&v, true).ok()) else {
        return Ok(None);
    };
    let (saved, digest): (String, String) = serde_json::from_slice(&bytes)?;
    ensure!(saved == key, "Cache key mismatch");
    let file = match open_module(root, &digest) {
        Ok((_, file)) => file,
        Err(_) => {
            // Only an explicit build under the writer lock may repair an authenticated cache entry.
            let path = root.join("objects").join(format!("{digest}.cubin"));
            if path.try_exists()? {
                let confined = object(root, &digest)?;
                fs::rename(
                    &confined,
                    confined.with_extension(format!("invalid-{}", Uuid::new_v4())),
                )?;
            }
            open(root)?.execute("DELETE FROM modules WHERE key=?", [key])?;
            return Ok(None);
        }
    };
    Ok(Some((digest, file.metadata()?.len() as usize)))
}

pub(super) fn cache(root: &Path, key: &str, digest: &str) -> Result<()> {
    let signed = protect(&serde_json::to_vec(&(key, digest))?, false)?;
    open(root)?.execute(
        "INSERT OR REPLACE INTO modules VALUES(?1,?2)",
        params![key, signed],
    )?;
    Ok(())
}

pub(super) fn load(root: &Path, id: &str, model: &str) -> Result<Manifest> {
    let data: String = open(root)?.query_row(
        "SELECT data FROM runs WHERE id=? AND model=? AND state='recommended'",
        params![id, model],
        |row| row.get(0),
    )?;
    let doc: Value = serde_json::from_str(&data)?;
    let seal: Vec<u8> = serde_json::from_value(doc["seal"].clone())?;
    let m: Manifest = serde_json::from_slice(&protect(&seal, true)?)?;
    ensure!(
        m.run == id
            && m.model == model
            && match &m.executor {
                Executor::Cuda { compiler, .. } =>
                    *compiler == compiler::compiler_key()
                        && m.profile.as_ref().is_none_or(|p| p.tuning.is_none()),
                Executor::Official { runtime } => runtime.compatible(&m),
            },
        "Incompatible engine"
    );
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn atomic_binding_and_recovery() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let guard = lock(root)?;
        assert!(lock(root).is_err());
        record(root, "1", "test", "running", &json!({}))?;
        assert_eq!(history(root)?[0]["state"], "running");
        drop(guard);
        assert_eq!(history(root)?[0]["state"], "interrupted");
        assert!(load(root, "1", "test").is_err());
        assert!(object(root, "../bad").is_err());
        assert!(switch(root, "test", 0, Some("1"), false).is_err());
        record(root, "1", "test", "recommended", &json!({}))?;
        switch(root, "test", 0, Some("1"), false)?;
        assert!(switch(root, "test", 0, None, true).is_err());
        assert_eq!(binding(root, "test")?.1.as_deref(), Some("1"));
        switch(root, "test", 1, None, true)?;
        assert_eq!(binding(root, "test")?, (2, None, None));
        Ok(())
    }
    #[cfg(windows)]
    #[test]
    fn seal_rejects_corruption() -> Result<()> {
        let mut data = protect(b"integrity", false)?;
        assert_eq!(protect(&data, true)?, b"integrity");
        let i = data.len() / 2;
        data[i] ^= 1;
        assert!(protect(&data, true).is_err());
        Ok(())
    }
}
