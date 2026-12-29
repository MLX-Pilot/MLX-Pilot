use super::{
    command_error, confined_file, io_error, unavailable, ProviderError, StrataRuntime,
    PREPARE_TIMEOUT,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tokio::process::Command;

pub(super) fn variant(model: &Path) -> Option<&str> {
    let name = model
        .file_name()?
        .to_str()?
        .strip_prefix("Qwen4-35B-A3B-")?
        .strip_suffix("-00001-of-00002.gguf")?;
    matches!(
        name,
        "GSQ-RCO-Q3_K_XXS" | "GSQ-RCO-Q3_K" | "GSQ-RCO-Q3_K_XL" | "GSQ-RCO-Q4_K_S"
    )
    .then_some(name)
}

pub(super) fn projector(dir: &Path) -> Option<PathBuf> {
    ["mmproj-Qwen4-35B-A3B-BF16.gguf", "mmproj-BF16.gguf"]
        .iter()
        .find_map(|name| confined_file(dir, &dir.join(name)))
}

#[derive(Serialize, Deserialize)]
pub(super) struct Files {
    pub(super) shard1: PathBuf,
    pub(super) shard2: PathBuf,
    mmproj: Option<PathBuf>,
}

impl Files {
    pub(super) fn configure(
        &self,
        command: &mut Command,
        vision: bool,
    ) -> Result<(), ProviderError> {
        let bf16 = self
            .shard2
            .file_name()
            .is_some_and(|n| n == "Qwen4-35B-A3B-ngram-BF16.gguf");
        command.args(["--ple", if bf16 { "bf16" } else { "default" }]);
        let mut bind = |role: &str, path: &Path| {
            command
                .arg("--gguf-file")
                .arg(format!("{role}={}", super::engine_path(path).display()));
        };
        bind("shard1", &self.shard1);
        if !bf16 {
            bind("shard2", &self.shard2);
        }
        if vision {
            bind(
                "mmproj",
                self.mmproj.as_deref().ok_or_else(|| {
                    unavailable("Qwen4 requires a verified local GGUF image projector")
                })?,
            );
        }
        Ok(())
    }
}

// Control's generic importer expects numbered shards. GSQ-RCO uses a shared n-gram table instead.
pub(super) async fn scan(
    runtime: &StrataRuntime,
    model: &Path,
    variant: &str,
    verify: bool,
) -> Result<Value, ProviderError> {
    let timeout = if verify {
        PREPARE_TIMEOUT
    } else {
        std::time::Duration::from_secs(45)
    };
    let output = runtime
        .command("strata.py", &runtime.root)?
        .arg("scan")
        .arg(model)
        .args([
            "--no-pictures",
            "--no-draft",
            "--verify",
            if verify { "sha" } else { "size" },
            "--output",
            "json",
        ])
        .output();
    let output = tokio::time::timeout(timeout, output)
        .await
        .map_err(|_| ProviderError::Timeout {
            seconds: timeout.as_secs(),
        })?
        .map_err(io_error("Scan Strata GGUF files"))?;
    let result: Value = serde_json::from_slice(&output.stdout)
        .map_err(|_| command_error("scan Qwen4 GGUF files", &output))?;
    if result["schema_version"] != 1 || !output.status.success() || result["ok"] != true {
        return Err(unavailable("Strata could not scan the Qwen4 GGUF files"));
    }
    Ok(plan(model, variant, verify, &result))
}

fn plan(model: &Path, variant: &str, verify: bool, scan: &Value) -> Value {
    let dir = model.parent().expect("absolute catalog file");
    let build = scan["builds"].as_array().and_then(|builds| {
        builds.iter().find(|b| {
            b["family"] == "qwen4-35b-a3b" && b["model"] == variant && b["can_start"] == true
        })
    });
    let file = |role: &str| {
        let entry = build?["files"]
            .as_array()?
            .iter()
            .find(|f| f["role"] == role)?;
        if !(entry["verified"] == "yes" || (!verify && entry["verified"] == "size")) {
            return None;
        }
        confined_file(dir, Path::new(entry["path"].as_str()?))
    };
    if let (Some(shard1), Some(shard2)) = (file("shard1"), file("shard2")) {
        if shard1 == model {
            let files = Files {
                shard1,
                shard2,
                mmproj: file("mmproj"),
            };
            return json!({
                "file_set_status": "plausible", "model_dir": dir, "kquant": files,
                "candidate_selection": {"family": "qwen4-35b-a3b", "model": variant}
            });
        }
    }
    json!({"issues": ["missing_or_invalid_shard"],
        "plain_issues": ["Place the published Qwen4 K-quant and its Q8_0 or BF16 n-gram table together. Check both files against the upstream SHA-256 values."]})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strata_runtime::ImportModel;

    #[test]
    fn kquants_require_the_selected_file_and_a_verified_table() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().canonicalize().unwrap();
        let table = dir.join("Qwen4-35B-A3B-ngram-BF16.gguf");
        std::fs::write(&table, []).unwrap();
        assert!(variant(&table).is_none());
        for quant in ["Q3_K_XXS", "Q3_K", "Q3_K_XL", "Q4_K_S"] {
            let model = dir.join(format!("Qwen4-35B-A3B-GSQ-RCO-{quant}-00001-of-00002.gguf"));
            std::fs::write(&model, []).unwrap();
            let name = variant(&model).unwrap();
            let mut scan = json!({"builds":[{"model":name, "family":"qwen4-35b-a3b","can_start":true,
                "files":[{"role":"shard1","path":model,"verified":"yes"},
                         {"role":"shard2","path":table,"verified":"size"}]}]});
            let parse =
                |scan: &Value, verify| ImportModel::parse(&plan(&model, name, verify, scan));
            assert!(parse(&scan, false).is_ok());
            assert!(parse(&scan, true).is_err());
            scan["builds"][0]["files"][1]["verified"] = json!("yes");
            let files = parse(&scan, true).unwrap().kquant.unwrap();
            let mut cmd = Command::new("setup");
            files.configure(&mut cmd, false).unwrap();
            assert!(cmd.as_std().get_args().any(|arg| arg == "bf16"));
            assert!(files.configure(&mut cmd, true).is_err());
            scan["builds"][0]["files"][0]["path"] = json!(table);
            assert!(parse(&scan, true).is_err());
            scan["builds"][0]["files"] = json!([]);
            assert!(parse(&scan, false).is_err());
        }
    }
}
