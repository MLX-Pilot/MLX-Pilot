//! Export and score the historical Strata corpus without a running daemon.
//!
//!     cargo run -q -p mlx-engine-builder --example portable_cases -- plan > plan.json
//!     cargo run -q -p mlx-engine-builder --example portable_cases -- score < answers.jsonl > scores.jsonl
//!
//! Plan emits a JSON array in request order. Send each prompt as a single user
//! message. Score accepts a nonempty subset of unique {"id","answer"} records,
//! one per line, with the exact visible UTF-8 answer. Pipe them in memory to
//! avoid saving model text. Output is JSONL in input order. A null "ok" means
//! a throughput-only case. Timing and completion limits are checked separately.

use anyhow::{bail, ensure, Context, Result};
use mlx_engine_builder::bench::{cases_historical, sha256, Case};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{self, BufRead, Write};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    id: String,
    answer: String,
}

fn metadata(case: &Case) -> Value {
    json!({
        "id": case.id,
        "group": case.group,
        "max_tokens": case.max_tokens,
        "prompt_sha256": sha256(&case.prompt),
    })
}

fn plan() -> Vec<Value> {
    cases_historical()
        .into_iter()
        .map(|case| {
            let mut row = metadata(&case);
            row["prompt"] = Value::String(case.prompt);
            row
        })
        .collect()
}

fn score(input: impl BufRead) -> Result<Vec<Value>> {
    let cases = cases_historical();
    let mut remaining: HashMap<_, _> = cases.iter().map(|c| (c.id.as_str(), c)).collect();
    let mut scores = Vec::new();
    for (i, line) in input.lines().enumerate() {
        let n = i + 1;
        // Avoid exposing generated text via serde errors or partial output.
        let Answer { id, answer } = serde_json::from_str(&line?)
            .map_err(|_| anyhow::anyhow!("Invalid answer record on line {n}"))?;
        let case = remaining
            .remove(id.as_str())
            .with_context(|| format!("Unknown or duplicate case on line {n}"))?;
        let mut row = metadata(case);
        row["answer_sha256"] = json!(sha256(&answer));
        row["ok"] = json!(case.grade(&answer));
        scores.push(row);
    }
    ensure!(!scores.is_empty(), "Expected at least one answer");
    Ok(scores)
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let mut out = io::stdout().lock();
    match (args.next().as_deref(), args.next()) {
        (Some("plan"), None) => writeln!(out, "{}", json!(plan()))?,
        (Some("score"), None) => {
            for row in score(io::stdin().lock())? {
                writeln!(out, "{row}")?;
            }
        }
        _ => bail!("Usage: portable_cases plan|score"),
    }
    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exported_prompts_preserve_order_limits_and_exact_text() {
        let rows = plan();
        assert_eq!(rows.len(), 23);
        for (row, case) in rows.iter().zip(cases_historical()) {
            assert_eq!(row["id"], case.id);
            assert_eq!(row["max_tokens"], case.max_tokens);
            assert_eq!(row["prompt"], case.prompt);
            assert_eq!(row["prompt_sha256"], sha256(&case.prompt));
            assert!(row.get("expected").is_none());
        }
    }

    #[test]
    fn scores_subset_without_exposing_text_or_normalizing_hashes() {
        let input = r#"{"id":"quality-4","answer":"**CIDADÃOS**."}
{"id":"repeat-0","answer":"private"}
{"id":"json-0","answer":"[]"}"#;
        let rows = score(input.as_bytes()).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0]["id"], "quality-4");
        assert_eq!(rows[0]["ok"], true);
        assert_eq!(rows[0]["answer_sha256"], sha256("**CIDADÃOS**."));
        assert_eq!(rows[1]["prompt_sha256"], plan()[1]["prompt_sha256"]);
        assert_eq!(rows[1]["ok"], Value::Null);
        assert_eq!(rows[2]["ok"], false);
        assert!(!json!(rows).to_string().contains("private"));
    }

    #[test]
    fn rejects_empty_unknown_malformed_and_duplicate_inputs() {
        let row = r#"{"id":"quality-0","answer":"private"}"#;
        for input in [
            "",
            r#"{"id":"private","answer":"90"}"#,
            r#"{"id":"quality-0","answer":{"private":90}}"#,
            r#"{"id":"quality-0","private":1}"#,
            &format!("{row}\n{row}"),
        ] {
            let error = score(input.as_bytes()).unwrap_err();
            assert!(!format!("{error:#}").contains("private"));
        }
    }
}
