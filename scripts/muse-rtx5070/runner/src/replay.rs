//! Validate complete, sanitized runs without connecting to a server.
use super::{grade, hash, plan, Endpoint, Job};
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use std::{collections::HashMap, io::BufRead};

// A nullable counter must still have a key. Serde's default for Option<T>
// would silently accept an absent key. Reject unknown and duplicate keys too.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    run: String,
    plan: String,
    id: String,
    prompt_hash: String,
    limit: u32,
    model: String,
    effort: String,
    answer_hash: String,
    answer_chars: usize,
    reason_chars: usize,
    tokens: u32,
    total_ms: f64,
    e2e: f64,
    finish: String,
    #[serde(deserialize_with = "Option::deserialize")]
    score: Option<bool>,
    #[serde(deserialize_with = "Option::deserialize")]
    ttft: Option<f64>,
    #[serde(deserialize_with = "Option::deserialize")]
    visible_ms: Option<f64>,
    #[serde(deserialize_with = "Option::deserialize")]
    decode: Option<f64>,
    #[serde(deserialize_with = "Option::deserialize")]
    prefill: Option<f64>,
    #[serde(deserialize_with = "Option::deserialize")]
    prompt_tokens: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    cache_n: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    draft_n: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    draft_n_accepted: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    reasoning_tokens: Option<u32>,
    #[serde(deserialize_with = "Option::deserialize")]
    visible_tokens: Option<u32>,
    #[serde(deserialize_with = "Option::deserialize")]
    retokenized_visible_tokens: Option<u64>,
}

impl Row {
    fn check(&self, job: &Job) -> Result<()> {
        let (id, prompt, limit) = job;
        ensure!(
            self.id == *id && self.limit == *limit && self.prompt_hash == hash(prompt.as_bytes()),
            "incorrect case, order, prompt hash or limit"
        );
        let endpoint = Endpoint::parse(&self.effort)?;
        if let Endpoint::Muse(mode) = endpoint {
            ensure!(
                matches!(mode, "low" | "medium" | "high" | "off" | "none" | "minimal"),
                "unknown mode"
            );
        }
        ensure!(endpoint.accepts_model(&self.model), "model mismatch");
        ensure!(
            self.answer_hash.len() == 64
                && self
                    .answer_hash
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
                && (self.answer_chars == 0) == (self.answer_hash == hash(b"")),
            "invalid answer hash"
        );
        ensure!(
            (1..=*limit).contains(&self.tokens),
            "invalid completion count"
        );
        ensure!(
            self.total_ms > 0.
                && self.e2e > 0.
                && (self.e2e * self.total_ms / 1000. - f64::from(self.tokens)).abs() < 1e-6,
            "invalid total time or e2e"
        );
        ensure!(
            [self.decode, self.prefill]
                .into_iter()
                .flatten()
                .all(|r| r >= 0.),
            "negative rate"
        );
        ensure!(
            self.ttft.is_some() == (self.answer_chars > 0 || self.reason_chars > 0)
                && self.ttft.is_none_or(|t| (0.0..=self.total_ms).contains(&t))
                && self.visible_ms.is_none_or(|v| self.answer_chars > 0
                    && self.ttft.is_some_and(|t| (t..=self.total_ms).contains(&v))),
            "invalid first token or visible timing"
        );
        if let (Some(cached), Some(prompt)) = (self.cache_n, self.prompt_tokens) {
            ensure!(cached <= prompt, "invalid cache count");
        }
        if let (Some(accepted), Some(drafts)) = (self.draft_n_accepted, self.draft_n) {
            ensure!(accepted <= drafts, "invalid draft count");
        }
        ensure!(
            self.reasoning_tokens
                .unwrap_or(0)
                .saturating_add(self.visible_tokens.unwrap_or(0))
                <= self.tokens,
            "invalid completion breakdown"
        );
        ensure!(
            self.retokenized_visible_tokens
                .is_none_or(|n| endpoint.llama() && (self.answer_chars > 0 || n == 0)),
            "invalid visible retokenization"
        );
        ensure!(
            matches!(self.finish.as_str(), "stop" | "length"),
            "invalid finish"
        );
        ensure!(
            self.score.is_some() == grade(job, "").is_some()
                && (self.score != Some(true)
                    || (self.finish == "stop" && self.visible_ms.is_some())),
            "inconsistent score"
        );
        Ok(())
    }
}

struct Run {
    plan: String,
    mode: String,
    model: String,
    remaining: std::vec::IntoIter<Job>,
}

fn check_line(runs: &mut HashMap<String, Run>, line: &str, window: Option<u64>) -> Result<()> {
    ensure!(line.trim_start().starts_with('{'), "expected object");
    // Never echo unexpected keys or values from an unsanitized file.
    let row: Row = serde_json::from_str(line)
        .ok()
        .context("invalid JSON, fields or types")?;
    ensure!(
        (1..=128).contains(&row.run.len())
            && row
                .run
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.+".contains(&b)),
        "invalid run label"
    );
    if let Some(window) = window {
        // Cache reuse does not shorten the logical input. The output cap
        // includes reasoning, even if the server stopped before reaching it.
        ensure!(
            row.prompt_tokens.is_some_and(|n| n > 0
                && n.checked_add(u64::from(row.limit))
                    .is_some_and(|n| n <= window)),
            "missing prompt count or context exceeded"
        );
    }
    let run = match runs.entry(row.run.clone()) {
        std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
        std::collections::hash_map::Entry::Vacant(e) => e.insert(Run {
            plan: row.plan.clone(),
            mode: row.effort.clone(),
            model: row.model.clone(),
            remaining: plan(&row.plan)?.into_iter(),
        }),
    };
    ensure!(
        run.plan == row.plan && run.mode == row.effort && run.model == row.model,
        "plan, model or mode changed within run"
    );
    let job = run.remaining.next().context("extra case in run")?;
    row.check(&job)
}

pub fn validate(reader: impl BufRead) -> Result<(usize, usize)> {
    validate_window(reader, None)
}

pub fn validate_window(reader: impl BufRead, window: Option<u64>) -> Result<(usize, usize)> {
    let mut runs = HashMap::new();
    let mut count = 0;
    for line in reader.lines() {
        count += 1;
        check_line(&mut runs, &line?, window).with_context(|| format!("line {count}"))?;
    }
    ensure!(count > 0, "empty replay");
    ensure!(
        runs.values().all(|run| run.remaining.len() == 0),
        "incomplete run"
    );
    Ok((runs.len(), count))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{result_row, Capture};
    use serde_json::{json, Value};

    fn rows(name: &str, mode: &str) -> Vec<Value> {
        let cap = Capture {
            first: Some(10.),
            visible: Some(20.),
            answer: "teste".into(),
            usage: json!({"completion_tokens":4}),
            finish: Some("stop".into()),
            done: true,
            ..Capture::default()
        };
        plan(name)
            .unwrap()
            .iter()
            .map(|job| {
                let mut row = result_row(&cap, mode, job, 30., true, false).unwrap();
                row["run"] = json!(format!("test-{name}"));
                row["plan"] = json!(name);
                row
            })
            .collect()
    }
    fn as_lines(rows: &[Value]) -> String {
        rows.iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    }
    #[test]
    fn explicit_window_includes_cached_input_and_full_reasoning_limit() {
        let mut data = rows("q53", "qwen-omlx-high");
        for row in &mut data {
            row["prompt_tokens"] = json!(4096 - row["limit"].as_u64().unwrap());
            row["cache_n"] = row["prompt_tokens"].clone();
        }
        let check = |rows: &[Value]| validate_window(as_lines(rows).as_bytes(), Some(4096));
        assert!(check(&data).is_ok());
        let extra = data[0]["prompt_tokens"].as_u64().unwrap() + 1;
        for invalid in [json!(extra), json!(null), json!(u64::MAX)] {
            data[0]["prompt_tokens"] = invalid;
            assert!(check(&data).is_err());
            assert!(validate(as_lines(&data).as_bytes()).is_ok());
        }
    }

    #[test]
    fn q53_high_replay_checks_the_selected_budget() {
        let mut data = rows("q53", "qwen-omlx-high");
        data.extend(rows("q53-room", "qwen-omlx-high"));
        data.extend(rows("q53-wide", "qwen-omlx-high"));
        assert_eq!(validate(as_lines(&data).as_bytes()).unwrap(), (3, 159));
        data[53]["limit"] = json!(64);
        assert!(validate(as_lines(&data).as_bytes()).is_err());
        data[53]["limit"] = json!(1024);
        data[58]["limit"] = json!(128);
        assert!(validate(as_lines(&data).as_bytes()).is_err());
    }

    #[test]
    fn q53_accepts_a_fixed_local_alias_and_rejects_a_mid_run_change() {
        let mut data = rows("q53", "qwen-omlx");
        let alias = "Qwen4-35B-A3B-4bit-text";
        for row in &mut data {
            row["model"] = json!(alias);
        }
        assert_eq!(validate(as_lines(&data).as_bytes()).unwrap(), (1, 53));
        data[1]["model"] = json!("other");
        assert!(validate(as_lines(&data).as_bytes()).is_err());
    }

    #[test]
    fn full_runs_validate_including_warmups() {
        let mut data = rows("probe", "low");
        data.extend(rows("main", "qwen-omlx"));
        data.extend(rows("visible", "qwen-llama-low"));
        assert_eq!(validate(as_lines(&data).as_bytes()).unwrap(), (3, 35));
    }
    #[test]
    fn reject_missing_reordered_duplicate_or_truncated_cases() {
        let mut data = rows("probe", "low");
        assert!(validate(&b""[..]).is_err());
        assert!(validate(as_lines(&data[1..]).as_bytes()).is_err());
        assert!(validate(as_lines(&data[..3]).as_bytes()).is_err());
        data.swap(2, 3);
        assert!(validate(as_lines(&data).as_bytes()).is_err());
        data.swap(2, 3);
        data.push(data[0].clone());
        assert!(validate(as_lines(&data).as_bytes()).is_err());
    }
    #[test]
    fn reject_private_or_missing_fields_even_if_null_and_duplicate_keys() {
        let mut data = rows("probe", "low");
        let twice = as_lines(&data).replacen('{', "{\"score\":null,", 1);
        assert!(validate(twice.as_bytes()).is_err());
        for key in ["answer", "usage", "timings", "reasoning_content", "private"] {
            data[0][key] = Value::Null;
            assert!(validate(as_lines(&data).as_bytes()).is_err(), "{key}");
            data[0].as_object_mut().unwrap().remove(key);
        }
        data[0].as_object_mut().unwrap().remove("draft_n");
        assert!(validate(as_lines(&data).as_bytes()).is_err());
    }
    #[test]
    fn reject_bad_metrics_and_claims_of_success() {
        let data = rows("probe", "low");
        for (key, bad) in [
            ("score", json!(true)),
            ("answer_hash", json!("secret")),
            ("prompt_hash", json!("wrong")),
            ("limit", json!(512)),
            ("tokens", json!(49)),
            ("e2e", json!(3.0)),
            ("decode", json!(-1)),
            ("ttft", json!(25.)),
            ("reasoning_tokens", json!(5)),
            ("visible_tokens", json!("0")),
            ("cache_n", json!(-1)),
            ("run", json!("/private/path")),
            ("model", json!("other")),
            ("plan", json!("visible")),
        ] {
            let mut changed = data.clone();
            changed[1][key] = bad;
            assert!(validate(as_lines(&changed).as_bytes()).is_err(), "{key}");
        }
        let mut quality = rows("quality", "qwen-llama");
        quality[1]["finish"] = json!("length");
        quality[1]["score"] = json!(true);
        assert!(validate(as_lines(&quality).as_bytes()).is_err());
    }
}
