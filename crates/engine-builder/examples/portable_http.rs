//! Run the historical Strata prompts against one already running local server.
//!
//!     cargo run -q -p mlx-engine-builder --example portable_http -- label out.jsonl \
//!         --port 8080 --pid 1234 --model test --suite probe
//!
//! Pass --omlx for oMLX. Each JSONL record includes the visible answer's hash
//! and grade, never its contents. Memory is sampled after each request.

use anyhow::{bail, ensure, Context, Result};
use chrono::{SecondsFormat, Utc};
use mlx_engine_builder::bench::{cases_historical, sha256, Case};
use reqwest::{redirect::Policy, Client, RequestBuilder};
use serde::Serialize;
use serde_json::{json, Value};
use std::fs::OpenOptions;
use std::io::Write;
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

const MAX_BYTES: usize = 1024 * 1024;

struct Args {
    label: String,
    output: String,
    suite: String,
    port: u16,
    pid: u32,
    model: String,
    omlx: bool,
}

fn parse(mut args: impl Iterator<Item = String>) -> Result<Args> {
    let mut opts = Args {
        label: args.next().context("Expected run label")?,
        output: args.next().context("Expected JSONL output path")?,
        suite: "probe".into(),
        model: "test".into(),
        port: 0,
        pid: 0,
        omlx: false,
    };
    while let Some(flag) = args.next() {
        let mut value = || args.next().context("Missing option value");
        match flag.as_str() {
            "--port" => opts.port = value()?.parse()?,
            "--pid" => opts.pid = value()?.parse()?,
            "--model" => opts.model = value()?,
            "--suite" => opts.suite = value()?,
            "--omlx" => opts.omlx = true,
            _ => bail!("Unexpected option"),
        }
    }
    ensure!(opts.port != 0 && opts.pid != 0, "Expected --port and --pid");
    ensure!(!opts.model.trim().is_empty(), "Empty model");
    Ok(opts)
}

fn cases(suite: &str) -> Result<Vec<Case>> {
    let mut rows = cases_historical();
    match suite {
        "historical" => {}
        "probe" => rows.truncate(20),
        "screen" => {
            rows.truncate(20);
            rows.retain(|c| c.group == "quality" || c.id.ends_with("-0"));
        }
        "lists" => {
            rows.drain(1..20);
        }
        _ => bail!("Expected historical, probe, screen or lists"),
    }
    Ok(rows)
}

// Field order is part of the portable inference-v1 messages digest.
#[derive(Serialize)]
struct Message<'a> {
    role: &'static str,
    content: &'a str,
}

#[derive(Serialize)]
struct Payload<'a> {
    messages: [Message<'a>; 1],
    #[serde(flatten)]
    options: Value,
}

fn request(client: &Client, opts: &Args, case: &Case) -> Result<(RequestBuilder, String)> {
    let messages = [Message {
        role: "user",
        content: &case.prompt,
    }];
    let digest = sha256(&serde_json::to_string(&messages)?);
    let mut options = json!({
        "model": opts.model, "stream": true, "temperature": 0,
        "max_tokens": case.max_tokens, "stream_options": {"include_usage": true},
        "chat_template_kwargs": {"enable_thinking": false}
    });
    let mut req = client.post(format!(
        "http://127.0.0.1:{}/v1/chat/completions",
        opts.port
    ));
    if opts.omlx {
        options["chat_template_kwargs"]["reasoning_effort"] = json!("off");
        req = req.header("X-oMLX-Cache", "off");
    } else {
        options["cache_prompt"] = json!(false);
    }
    Ok((req.json(&Payload { messages, options }), digest))
}

#[derive(Default)]
struct Stream {
    line: Vec<u8>,
    data: Vec<u8>,
    answer: String,
    ttft: Option<f64>,
    finish: Option<String>,
    usage: Value,
    timing: Value,
    cached: Option<u64>,
}

impl Stream {
    // A network chunk can end mid-codepoint or contain several SSE events.
    fn feed(&mut self, bytes: &[u8], elapsed: f64) -> Result<bool> {
        for part in bytes.split_inclusive(|b| *b == b'\n') {
            ensure!(
                self.line.len() + self.data.len() + part.len() <= MAX_BYTES,
                "Oversized SSE event"
            );
            self.line.extend_from_slice(part);
            if !part.ends_with(b"\n") {
                continue;
            }
            let line = self.line.trim_ascii_end();
            if let Some(data) = line.strip_prefix(b"data:") {
                self.data.extend_from_slice(data);
                self.data.push(b'\n');
            } else if let Some(kind) = line.strip_prefix(b"event:") {
                ensure!(kind.trim_ascii() != b"error", "SSE error");
            } else if line.is_empty() && !self.data.is_empty() {
                if self.data.trim_ascii() == b"[DONE]" {
                    return Ok(true);
                }
                let event = serde_json::from_slice(&self.data).context("Invalid SSE JSON")?;
                self.data.clear();
                self.event(event, elapsed)?;
            }
            self.line.clear();
        }
        Ok(false)
    }

    fn event(&mut self, mut event: Value, elapsed: f64) -> Result<()> {
        ensure!(event["error"].is_null(), "Server stream error");
        let choices = event["choices"].as_array().context("Missing choices")?;
        ensure!(choices.len() <= 1, "Expected one choice");
        if let Some(choice) = choices.first() {
            ensure!(
                self.finish.is_none() && (choice["index"].is_null() || choice["index"] == 0),
                "Unexpected choice"
            );
            let delta = &choice["delta"];
            ensure!(
                delta.is_object()
                    && delta["tool_calls"].is_null()
                    && delta["function_call"].is_null(),
                "Expected text delta"
            );
            for key in ["reasoning_content", "reasoning"] {
                ensure!(
                    delta[key].is_null() || delta[key] == "",
                    "Unexpected reasoning"
                );
            }
            if !delta["content"].is_null() {
                let text = delta["content"].as_str().context("Invalid text")?;
                if !text.trim().is_empty() {
                    self.ttft.get_or_insert(elapsed);
                }
                ensure!(
                    self.answer.len() + text.len() <= MAX_BYTES,
                    "Oversized answer"
                );
                self.answer.push_str(text);
            }
            if !choice["finish_reason"].is_null() {
                let finish = choice["finish_reason"].as_str().context("Invalid finish")?;
                ensure!(matches!(finish, "length" | "stop"), "Unexpected finish");
                self.finish = Some(finish.to_owned());
            }
        }
        let usage = &event["usage"];
        let timing = &event["timings"];
        for key in ["completion_tokens_details", "prompt_tokens_details"] {
            ensure!(
                usage[key].is_null() || usage[key].is_object(),
                "Invalid token details"
            );
        }
        let reasoning = &usage["completion_tokens_details"]["reasoning_tokens"];
        ensure!(
            reasoning.is_null() || reasoning == 0,
            "Unexpected reasoning tokens"
        );
        for count in [
            &usage["prompt_tokens_details"]["cached_tokens"],
            &usage["cached_prompt_tokens"],
            &timing["cache_n"],
        ] {
            if !count.is_null() {
                ensure!(count == 0, "Unexpected prompt cache hit");
                self.cached = Some(0);
            }
        }
        for (key, target) in [("usage", &mut self.usage), ("timings", &mut self.timing)] {
            if !event[key].is_null() {
                ensure!(event[key].is_object(), "Invalid metrics");
                *target = event[key].take();
            }
        }
        Ok(())
    }

    fn row(self, case: &Case, total: f64) -> Result<Value> {
        let ttft = self.ttft.context("Missing visible answer")?;
        ensure!(ttft > 0.0 && total >= ttft, "Invalid response duration");
        let finish = self.finish.context("Missing finish reason")?;
        let answer = self.answer.to_ascii_lowercase();
        ensure!(
            !answer.contains("<think>") && !answer.contains("</think>"),
            "Unexpected thinking"
        );
        let usage = self.usage;
        let timing = self.timing;
        let tokens = usage["completion_tokens"]
            .as_u64()
            .context("Missing output count")?;
        let prompt = usage["prompt_tokens"]
            .as_u64()
            .context("Missing input count")?;
        let limit = u64::from(case.max_tokens);
        ensure!(
            tokens > 0 && tokens <= limit && prompt > 0 && prompt <= 4096 - limit,
            "Invalid token budget"
        );
        ensure!(
            usage["total_tokens"].is_null() || usage["total_tokens"] == tokens + prompt,
            "Inconsistent token counts"
        );
        let counter = |name: &str| -> Result<Option<u64>> {
            let n = &timing[name];
            if n.is_null() {
                Ok(None)
            } else {
                Ok(Some(n.as_u64().context("Invalid draft count")?))
            }
        };
        let drafts = counter("draft_n")?;
        let accepted = counter("draft_n_accepted")?;
        ensure!(
            drafts.is_some() == accepted.is_some() && accepted <= drafts,
            "Inconsistent draft counters"
        );
        let rate = |llama: &str, omlx: &str| -> Result<Option<f64>> {
            let value = if timing[llama].is_null() {
                &usage[omlx]
            } else {
                &timing[llama]
            };
            if value.is_null() {
                return Ok(None);
            }
            Ok(Some(
                value
                    .as_f64()
                    .filter(|v| *v >= 0.)
                    .context("Invalid token rate")?,
            ))
        };
        Ok(json!({
            "id": case.id, "group": case.group, "max_tokens": case.max_tokens,
            "prompt_sha256": sha256(&case.prompt), "answer_sha256": sha256(&self.answer),
            "ok": case.grade(&self.answer), "finish": finish,
            "tokens": tokens, "prompt_tokens": prompt, "cached": self.cached,
            "drafts": drafts, "accepted": accepted, "ttft_s": ttft, "total_s": total,
            "e2e_tps": tokens as f64 / total,
            "decode_tps": rate("predicted_per_second", "generation_tokens_per_second")?,
            "prefill_tps": rate("prompt_per_second", "prompt_tokens_per_second")?,
        }))
    }
}

async fn measure(client: &Client, opts: &Args, case: &Case) -> Result<Value> {
    let (req, hash) = request(client, opts, case)?;
    let started = Utc::now().to_rfc3339_opts(SecondsFormat::Micros, false);
    let start = Instant::now();
    let mut response = req.send().await?;
    ensure!(response.status() == 200, "HTTP {}", response.status());
    let mime = response
        .headers()
        .get("content-type")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    ensure!(
        mime.split(';').next() == Some("text/event-stream"),
        "Expected SSE response"
    );
    let mut stream = Stream::default();
    while let Some(bytes) = response.chunk().await? {
        let elapsed = start.elapsed().as_secs_f64();
        if stream.feed(&bytes, elapsed)? {
            let mut row = stream.row(case, elapsed)?;
            row["started"] = json!(started);
            row["messages_sha256"] = json!(hash);
            row["run"] = json!(opts.label);
            return Ok(row);
        }
    }
    bail!("Missing [DONE]")
}

fn memory(pid: u32) -> Result<(u64, f64)> {
    let mut sys = System::new();
    let pid = Pid::from_u32(pid);
    sys.refresh_memory();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        false,
        ProcessRefreshKind::new().with_memory(),
    );
    let rss = sys.process(pid).context("Server PID not found")?.memory();
    Ok((rss, sys.used_swap() as f64 / 1048576.0))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let opts = parse(std::env::args().skip(1))?;
    let cases = cases(&opts.suite)?;
    memory(opts.pid)?;
    let client = Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .pool_max_idle_per_host(0)
        .read_timeout(Duration::from_secs(180))
        .timeout(Duration::from_secs(1800))
        .build()?;
    let mut file = OpenOptions::new();
    file.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut file, 0o600);
    let mut out = file.open(&opts.output)?;
    for case in cases {
        let mut row = measure(&client, &opts, &case)
            .await
            .with_context(|| case.id.clone())?;
        let (rss, swap) = memory(opts.pid)?;
        row["rss_bytes"] = json!(rss);
        row["swap_mib"] = json!(swap);
        writeln!(out, "{row}")?;
        println!(
            "{} {} {} {} {} {:.2} s {:.2} MiB",
            opts.label,
            case.id,
            row["ok"],
            row["tokens"],
            row["decode_tps"],
            row["total_s"].as_f64().context("Invalid duration")?,
            swap
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_suites_request_controls_and_inference_v1_digest() -> Result<()> {
        for (name, len) in [
            ("screen", 12),
            ("lists", 4),
            ("probe", 20),
            ("historical", 23),
        ] {
            assert_eq!(cases(name)?.len(), len);
        }
        let mut opts = parse(
            "run out --port 1234 --pid 5"
                .split_whitespace()
                .map(str::to_owned),
        )?;
        let case = &cases("probe")?[0];
        for omlx in [false, true] {
            opts.omlx = omlx;
            let (req, digest) = request(&Client::new(), &opts, case)?;
            assert_eq!(
                digest,
                "75cbdecde247546a03de155713ce7e23b8f838bce3decebfc7c471906410a6ee"
            );
            let req = req.build()?;
            let body: Value = serde_json::from_slice(req.body().unwrap().as_bytes().unwrap())?;
            assert_eq!(req.url().host_str(), Some("127.0.0.1"));
            assert_eq!(body["messages"][0]["content"], case.prompt);
            assert_eq!(body["chat_template_kwargs"]["enable_thinking"], false);
            if omlx {
                assert_eq!(req.headers()["X-oMLX-Cache"], "off");
                assert_eq!(body["chat_template_kwargs"]["reasoning_effort"], "off");
            } else {
                assert_eq!(body["cache_prompt"], false);
            }
        }
        Ok(())
    }

    #[test]
    fn fragmented_sse_records_visible_ttft_and_llama_drafts() -> Result<()> {
        let mut stream = Stream::default();
        let blank = r#"data: {"choices":[{"delta":{"content":" "}}]}"#;
        assert!(!stream.feed(format!("{blank}\r\n\r\n").as_bytes(), 0.5)?);
        let text = r#"data: {"choices":[{"delta":{"content":"CIDADÃOS"},
data: "finish_reason":"stop"}], "timings":{"predicted_per_second":8,"prompt_per_second":44,"draft_n":7,"draft_n_accepted":2,"cache_n":0}}

"#;
        for b in text.bytes() {
            assert!(!stream.feed(&[b], 1.)?);
        }
        let last = r#"data: {"choices":[],"usage":{"prompt_tokens":25,"completion_tokens":4}}

data: [DONE]

"#;
        assert!(stream.feed(last.as_bytes(), 2.)?);
        let row = stream.row(&cases("probe")?[16], 2.)?;
        assert_eq!(row["ok"], true);
        assert_eq!(row["answer_sha256"], sha256(" CIDADÃOS"));
        assert!(!row.to_string().contains("CIDADÃOS"));
        for (field, expected) in [
            ("drafts", 7.),
            ("accepted", 2.),
            ("cached", 0.),
            ("decode_tps", 8.),
            ("prefill_tps", 44.),
            ("ttft_s", 1.),
            ("e2e_tps", 2.),
        ] {
            assert_eq!(row[field].as_f64(), Some(expected));
        }
        Ok(())
    }

    #[test]
    fn omlx_native_rates_and_absent_draft_counters() -> Result<()> {
        let mut stream = Stream::default();
        stream.event(
            json!({"choices":[{"delta":{"content":"90"},"finish_reason":"stop"}]}),
            0.1,
        )?;
        stream.event(json!({"choices":[], "usage":{"prompt_tokens":16,"completion_tokens":2,
            "prompt_tokens_details":{"cached_tokens":0},"completion_tokens_details":{"reasoning_tokens":0},
            "generation_tokens_per_second":36.1,"prompt_tokens_per_second":221.4}}), 0.2)?;
        let row = stream.row(&cases("probe")?[12], 0.2)?;
        assert_eq!(row["ok"], true);
        assert_eq!(row["cached"], 0);
        assert_eq!(row["drafts"], Value::Null);
        assert_eq!(row["decode_tps"], 36.1);
        assert_eq!(row["prefill_tps"], 221.4);
        Ok(())
    }

    #[test]
    fn refuses_cache_reasoning_invalid_counts_and_incomplete_streams() {
        let case = &cases("probe").unwrap()[0];
        for event in [
            json!({"error":"private"}),
            json!({"choices":[{"delta":{"reasoning_content":"private"}}]}),
            json!({"choices":[],"usage":{"completion_tokens_details":{"reasoning_tokens":1}}}),
            json!({"choices":[],"timings":{"cache_n":1}}),
            json!({"choices":[],"usage":{"prompt_tokens_details":{"cached_tokens":1}}}),
        ] {
            let err = Stream::default().event(event, 0.2).unwrap_err();
            assert!(!format!("{err:#}").contains("private"));
        }
        for event in [
            json!({"choices":[]}),
            json!({"choices":[],"usage":{"prompt_tokens":4096,"completion_tokens":1}}),
            json!({"choices":[],"usage":{"prompt_tokens":4,"completion_tokens":65}}),
            json!({"choices":[],"usage":{"prompt_tokens":4,"completion_tokens":1},"timings":{"draft_n":2,"draft_n_accepted":3}}),
        ] {
            let mut stream = Stream::default();
            stream
                .event(
                    json!({"choices":[{"delta":{"content":"x"},"finish_reason":"stop"}]}),
                    0.1,
                )
                .unwrap();
            stream.event(event, 0.2).unwrap();
            assert!(stream.row(case, 0.2).is_err());
        }
    }
}
