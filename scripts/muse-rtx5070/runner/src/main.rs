mod endpoint;
mod q53;
mod quality;
mod replay;
use anyhow::{bail, ensure, Context, Result};
use endpoint::Endpoint;
use mlx_engine_builder::{
    bench::{cases, Suite},
    compiler::hash,
};
use reqwest::{redirect::Policy, Client};
use serde_json::{json, Value};
use std::{
    env,
    fs::OpenOptions,
    io::Write,
    time::{Duration, Instant},
};

type Job = (String, String, u32);

fn external_jobs(bytes: &[u8]) -> Result<Vec<Job>> {
    let jobs: Vec<Job> = serde_json::from_slice(bytes)?;
    let mut ids = std::collections::HashSet::new();
    ensure!(!jobs.is_empty(), "empty job list");
    for (id, prompt, limit) in &jobs {
        ensure!(
            !id.trim().is_empty()
                && ids.insert(id)
                && !prompt.trim().is_empty()
                && (1..=4096).contains(limit),
            "duplicate or invalid job: {id:?}"
        );
    }
    Ok(jobs)
}

fn plan(kind: &str) -> Result<Vec<Job>> {
    if matches!(kind, "q53" | "q53-room" | "q53-wide") {
        let mut jobs = q53::plan()?;
        for (id, _, limit) in &mut jobs {
            *limit = match kind {
                "q53-room" => 1024,
                "q53-wide" if id.starts_with("long-") => 1200,
                "q53-wide" => 3072,
                _ => *limit,
            };
        }
        return Ok(jobs);
    }
    let corpus = cases(Suite::Full);
    let by = |id: &str, cap: u32| {
        let c = corpus.iter().find(|x| x.id == id).unwrap();
        (id.to_owned(), c.prompt.clone(), cap)
    };
    let mut out = vec![by("warmup-0", 48)];
    let products = |i: usize| {
        let topic = ["papelaria", "ferramentas", "cozinha"][i];
        (format!("produtos-{i}"),format!("Categoria {topic}. Liste em um array JSON válido exatamente 10 produtos distintos com campos id (1 a 10), nome (em português), estoque (inteiro não negativo) e preco (número positivo). Responda só com JSON, sem Markdown."),640)
    };
    let pair = |i: usize| {
        [
            by(&format!("short-{i}"), 128),
            by(&format!("long-{i}"), 128),
        ]
    };
    match kind {
        "check" => {
            out.push(by("quality-0", 256));
            out.push(by("short-0", 96));
        }
        "probe" | "confirm" => {
            for (id, n) in [("short-0", 96), ("json-0", 160), ("short-1", 96)] {
                out.push(by(id, n));
            }
            if kind == "confirm" {
                out.extend(pair(2));
                out.extend(pair(3));
            }
        }
        "speed" | "main" => {
            for i in 0..5 {
                out.extend(pair(i));
            }
            out.push(by("code-0", 512));
            out.push(by("novo-0", 512));
            for i in 0..3 {
                out.push(products(i));
            }
        }
        "visible" | "visible-short" => {
            let group = if kind == "visible" { "long" } else { "short" };
            for i in 0..5 {
                out.push(by(&format!("{group}-{i}"), 512));
            }
        }
        "json60" => {
            for id in ["json-0", "loja-0", "tools-0"] {
                out.push(by(id, 3072));
            }
        }
        "practical" => {
            out.extend(pair(0));
            out.extend(pair(1));
            out.push(products(0));
        }
        "quality" | "mini" => {}
        _ => bail!("unknown plan"),
    }
    if matches!(kind, "quality" | "main" | "mini" | "practical") {
        for (id, p, n) in quality::cases() {
            if kind != "mini" || ["rust", "consulta", "caixas"].contains(&id) {
                out.push((id.into(), p, n))
            }
        }
    }
    Ok(out)
}
fn valid_list(answer: &str, n: usize) -> bool {
    let Ok(Value::Array(a)) = serde_json::from_str::<Value>(answer.trim()) else {
        return false;
    };
    let mut ids = std::collections::HashSet::new();
    let mut names = std::collections::HashSet::new();
    a.len() == n
        && a.iter().all(|row| {
            row.as_object().is_some_and(|x| x.len() == 4)
                && row["nome"].as_str().is_some_and(|name| {
                    !name.trim().is_empty() && names.insert(name.trim().to_lowercase())
                })
                && row["estoque"].is_u64()
                && row["preco"]
                    .as_f64()
                    .is_some_and(|x| if n == 10 { x > 0. } else { x >= 0. })
                && row["id"]
                    .as_u64()
                    .is_some_and(|id| (n != 10 || (1..=10).contains(&id)) && ids.insert(id))
        })
}
#[derive(Default)]
struct Capture {
    first: Option<f64>,
    visible: Option<f64>,
    answer: String,
    reason_chars: usize,
    usage: Value,
    timings: Value,
    finish: Option<String>,
    done: bool,
}
impl Capture {
    fn push(&mut self, s: &str, ms: f64) -> Result<()> {
        let Some(line) = s.trim().strip_prefix("data:") else {
            return Ok(());
        };
        ensure!(!self.done, "event after [DONE]");
        if line.trim() == "[DONE]" {
            self.done = true;
            return Ok(());
        }
        let v: Value = serde_json::from_str(line)?;
        ensure!(v["error"].is_null(), "server stream error");
        ensure!(
            v["choices"].as_array().is_none_or(|c| c.len() <= 1),
            "multiple choices"
        );
        let choice = &v["choices"][0];
        ensure!(
            choice["delta"]["tool_calls"].is_null() && choice["delta"]["function_call"].is_null(),
            "unexpected tool call"
        );
        for key in ["reasoning_content", "reasoning", "content"] {
            let Some(piece) = choice["delta"][key].as_str().filter(|s| !s.is_empty()) else {
                continue;
            };
            ensure!(self.finish.is_none(), "delta after finish_reason");
            self.first.get_or_insert(ms);
            if key == "content" {
                if !piece.trim().is_empty() {
                    self.visible.get_or_insert(ms);
                }
                ensure!(
                    self.answer.len() + piece.len() <= 1024 * 1024,
                    "oversized answer"
                );
                self.answer.push_str(piece);
            } else {
                self.reason_chars += piece.chars().count();
            }
        }
        if let Some(reason) = choice["finish_reason"].as_str() {
            ensure!(self.finish.is_none(), "duplicate finish_reason");
            ensure!(matches!(reason, "stop" | "length"), "invalid finish_reason");
            self.finish = Some(reason.to_owned())
        }
        for (key, dst) in [("usage", &mut self.usage), ("timings", &mut self.timings)] {
            if let Some(obj) = v[key].as_object() {
                for (k, value) in obj {
                    if value.is_number() {
                        dst[k] = value.clone();
                    } else if let Some(details) = value.as_object() {
                        ensure!(
                            dst[k].is_null() || dst[k].is_object(),
                            "inconsistent metric type"
                        );
                        // Some servers include extra metadata. Never persist free text here.
                        for (name, counter) in details {
                            if counter.is_number() {
                                dst[k][name] = counter.clone();
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
#[derive(Default)]
struct RunOptions {
    redact: bool,
    tokenize: bool,
    until_stop: bool,
}

async fn call(
    client: &Client,
    port: u16,
    mode: &str,
    model: &str,
    job: &Job,
    options: &RunOptions,
) -> Result<Value> {
    let endpoint = Endpoint::parse(mode)?;
    let req = endpoint.request(client, port, job, model, options.until_stop)?;
    let tic = Instant::now();
    let mut resp = req.send().await?;
    ensure!(resp.status().is_success(), "HTTP {}", resp.status());
    let mut cap = Capture::default();
    let mut buf = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        let ms = tic.elapsed().as_secs_f64() * 1000.;
        for line in chunk.split_inclusive(|&b| b == b'\n') {
            buf.extend_from_slice(line);
            ensure!(buf.len() < 1024 * 1024);
            if buf.ends_with(b"\n") {
                cap.push(std::str::from_utf8(&buf)?, ms)?;
                buf.clear();
            }
        }
    }
    let total = tic.elapsed().as_secs_f64() * 1000.;
    if !buf.is_empty() {
        cap.push(std::str::from_utf8(&buf)?, total)?;
    }
    let mut row = result_row(&cap, mode, job, total, options.redact, options.until_stop)?;
    row["model"] = json!(model);
    if options.tokenize {
        row["retokenized_visible_tokens"] =
            json!(endpoint::retokenize(client, port, &cap.answer).await?);
    }
    Ok(row)
}

fn grade((id, _, n): &Job, answer: &str) -> Option<bool> {
    if let Some(correct) = q53::score(id, answer) {
        return Some(correct);
    }
    let is_quality = quality::cases().iter().any(|x| x.0 == id);
    if is_quality {
        Some(quality::score(id, answer))
    } else if id.starts_with("produtos-") {
        Some(valid_list(answer, 10))
    } else if *n == 3072 && matches!(id.as_str(), "json-0" | "loja-0" | "tools-0") {
        Some(valid_list(answer, 60))
    } else if id == "quality-0" {
        Some(answer.trim() == "90")
    } else {
        None
    }
}

fn result_row(
    cap: &Capture,
    mode: &str,
    job: &Job,
    total: f64,
    redact: bool,
    until_stop: bool,
) -> Result<Value> {
    let (id, prompt, n) = job;
    let u = &cap.usage;
    let t = &cap.timings;
    ensure!(cap.done && cap.finish.is_some(), "Incomplete stream {id}");
    let lowered = cap.answer.to_ascii_lowercase();
    ensure!(
        !["<think>", "</think>", "to=self<|message|>"]
            .iter()
            .any(|marker| lowered.contains(marker)),
        "unparsed reasoning in {id}"
    );
    let count = u["completion_tokens"]
        .as_u64()
        .context("missing token count")?;
    ensure!(count > 0 && total > 0., "empty completion");
    ensure!(
        until_stop || count <= u64::from(*n),
        "completion exceeds limit"
    );
    let limit = if until_stop { -1 } else { i64::from(*n) };
    let speed = t["predicted_per_second"]
        .as_f64()
        .or_else(|| u["generation_tps"].as_f64())
        .or_else(|| u["generation_tokens_per_second"].as_f64());
    let prefill = t["prompt_per_second"]
        .as_f64()
        .or_else(|| u["prompt_tps"].as_f64())
        .or_else(|| u["prompt_tokens_per_second"].as_f64());
    let mut cached = None;
    for counter in [
        &t["cache_n"],
        &u["prompt_tokens_details"]["cached_tokens"],
        &u["cached_prompt_tokens"],
    ] {
        if let Some(value) = counter.as_u64() {
            ensure!(
                cached.is_none_or(|n| n == value),
                "inconsistent cache counters"
            );
            cached = Some(value);
        }
    }
    let drafts = t["draft_n"].as_u64();
    let accepted = t["draft_n_accepted"].as_u64();
    if let (Some(a), Some(d)) = (accepted, drafts) {
        ensure!(a <= d, "inconsistent draft counters");
    }
    let details = &u["completion_tokens_details"];
    let reasoning = details["reasoning_tokens"].as_u64();
    let visible = details["visible_tokens"].as_u64();
    ensure!(
        reasoning.unwrap_or(0).saturating_add(visible.unwrap_or(0)) <= count,
        "invalid token counters"
    );
    let score = grade(job, &cap.answer);
    let mut row = json!({
        "id": id, "prompt_hash": hash(prompt.as_bytes()), "limit": limit,
        "model": Endpoint::parse(mode)?.model(), "effort": mode,
        "ttft": cap.first, "visible_ms": cap.visible, "reason_chars": cap.reason_chars,
        "answer_hash": hash(cap.answer.as_bytes()), "answer_chars": cap.answer.chars().count(),
        "finish": cap.finish, "score": score.map(|s|s && cap.finish.as_deref()==Some("stop")),
        "total_ms": total, "tokens": count, "decode": speed, "prefill": prefill,
        "e2e": count as f64 * 1000. / total,
        "prompt_tokens": u["prompt_tokens"].as_u64(), "cache_n": cached,
        "draft_n": drafts, "draft_n_accepted": accepted,
        "reasoning_tokens": reasoning, "visible_tokens": visible, "retokenized_visible_tokens": null,
    });
    if !redact {
        row["answer"] = json!(cap.answer);
        row["usage"] = cap.usage.clone();
        row["timings"] = cap.timings.clone();
    }
    Ok(row)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args: Vec<_> = env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "--validate-replay") {
        ensure!(
            args.len() == 3 || (args.len() == 5 && args[3] == "--context"),
            "--validate-replay PATH.jsonl [--context TOKENS]"
        );
        let reader = std::io::BufReader::new(std::fs::File::open(&args[2])?);
        let (runs, rows) = match args.get(4) {
            Some(window) => replay::validate_window(reader, Some(window.parse()?))?,
            None => replay::validate(reader)?,
        };
        println!("OK: {runs} runs, {rows} rows including warmups");
        return Ok(());
    }
    ensure!(
        args.len() >= 5,
        "port mode plan file [--model ID] [--redact] [--tokenize-visible] [--until-stop] | --validate-replay PATH.jsonl [--context TOKENS]"
    );
    let mut run = RunOptions::default();
    let mut override_id = None;
    let mut flags = args[5..].iter();
    while let Some(flag) = flags.next() {
        match flag.as_str() {
            "--model" => {
                ensure!(override_id.is_none(), "duplicate --model");
                override_id = Some(flags.next().context("missing model ID")?.as_str());
            }
            "--redact" => run.redact = true,
            "--tokenize-visible" => run.tokenize = true,
            "--until-stop" => run.until_stop = true,
            _ => bail!("unknown option"),
        }
    }
    let port = args[1].parse::<u16>()?;
    let effort = &args[2];
    let endpoint = Endpoint::parse(effort)?;
    let model = override_id.unwrap_or_else(|| endpoint.model());
    ensure!(endpoint.accepts_model(model), "invalid model ID");
    ensure!(port != 0, "invalid port");
    ensure!(
        !run.tokenize || endpoint.llama(),
        "--tokenize-visible requires llama.cpp"
    );
    ensure!(
        !run.until_stop || matches!(endpoint, Endpoint::Strata(_)),
        "--until-stop requires Qwen on authenticated Strata"
    );
    ensure!(
        !run.until_stop || !args[3].starts_with("q53"),
        "q53 requires fixed output budgets"
    );
    // Only the command line may select files. Replay rows use embedded plans exclusively.
    let jobs = match args[3].strip_prefix('@') {
        Some(path) => external_jobs(&std::fs::read(path)?)?,
        None => plan(&args[3])?,
    };
    let mut client = Client::builder()
        .no_proxy()
        .pool_max_idle_per_host(0)
        .redirect(Policy::none());
    if !run.until_stop {
        client = client.timeout(Duration::from_secs(950));
    }
    let client = client.build()?;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut out = options.open(&args[4])?;
    for job in jobs {
        let row = call(&client, port, effort, model, &job, &run)
            .await
            .with_context(|| job.0.clone())?;
        writeln!(out, "{row}")?;
        out.flush()?;
        println!(
            "{} {} tokens, {:.2?} decode, {:.2?} e2e, {} chars thinking, score {}",
            job.0,
            row["tokens"],
            row["decode"].as_f64(),
            row["e2e"].as_f64(),
            row["reason_chars"],
            row["score"]
        );
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn qwen_until_stop_uses_the_requested_level_and_whole_context() {
        let job = ("sample".into(), "prompt".into(), 512);
        for (key, level) in [
            ("qwen", "off"),
            ("qwen-low", "low"),
            ("qwen-high", "high"),
            ("qwen-xhigh", "xhigh"),
        ] {
            let endpoint = Endpoint::parse(key).unwrap();
            let input = endpoint.request_body(&job, endpoint.model(), true).unwrap();
            assert_ne!(input["model"], "muse");
            assert_eq!(input["reasoning_effort"], level);
            assert_eq!(input["max_tokens"], -1);
            assert_eq!(input["reasoning_budget_tokens"], 0);
            assert_eq!(
                input["chat_template_kwargs"]["enable_thinking"] == false,
                level == "off"
            );
            assert_eq!(
                endpoint
                    .request_body(&job, endpoint.model(), false)
                    .unwrap()["max_tokens"],
                512
            );
        }
        assert!(Endpoint::parse("qwen-medium").is_err());
        assert!(Endpoint::parse("Qwen-high").is_err());
        for mode in ["low", "qwen-omlx-high", "qwen-llama", "qwen-local"] {
            let endpoint = Endpoint::parse(mode).unwrap();
            assert!(endpoint.request_body(&job, endpoint.model(), true).is_err());
        }
        let cap = Capture {
            usage: json!({"completion_tokens": 513}),
            finish: Some("stop".into()),
            done: true,
            ..Default::default()
        };
        assert!(result_row(&cap, "qwen-high", &job, 30., true, false).is_err());
        let row = result_row(&cap, "qwen-high", &job, 30., true, true).unwrap();
        assert_eq!(row["limit"], -1);
        assert_eq!(row["model"], "qwen4-35b-a3b-gsq-rco-q3_k");
    }
    #[test]
    fn external_plan_has_only_inputs() {
        assert!(plan("@jobs.json").is_err());
        let jobs = external_jobs(br#"[["a","question",512]]"#).unwrap();
        assert_eq!(jobs[0], ("a".into(), "question".into(), 512));
        assert!(external_jobs(br#"[["a","x",1],["a","y",1]]"#).is_err());
        assert!(external_jobs(br#"[["a","x",1,"answer"]]"#).is_err());
        assert!(external_jobs(br#"[["a","x",0]]"#).is_err());
    }
    #[test]
    fn streaming() {
        let mut c = Capture::default();
        c.push(
            r#"data: {"choices":[{"delta":{"reasoning_content":"abc"}}]}"#,
            10.,
        )
        .unwrap();
        c.push(r#"data: {"choices":[{"delta":{"content":"OK"},"finish_reason":"stop"}],"timings":{"predicted_per_second":25.0}}"#,90.).unwrap();
        c.push(
            r#"data: {"choices":[],"usage":{"completion_tokens":8}}"#,
            100.,
        )
        .unwrap();
        c.push("data: [DONE]", 105.).unwrap();
        assert_eq!(
            (c.first, c.visible, c.answer.as_str(), c.done),
            (Some(10.), Some(90.), "OK", true)
        );
        assert_eq!(c.usage["completion_tokens"], 8);
    }
    #[test]
    fn streaming_rejects_duplicate_done_after_split_usage() -> Result<()> {
        let mut c = Capture::default();
        c.push(r#"data: {"choices":[{"finish_reason":"stop"}]}"#, 1.)?;
        c.push(
            r#"data: {"choices":[],"usage":{"completion_tokens":3}}"#,
            2.,
        )?;
        c.push("data: [DONE]", 3.)?;
        c.push(": keep-alive", 4.)?;
        assert_eq!(c.usage["completion_tokens"], 3);
        assert!(c.push("data: [DONE]", 5.).is_err());
        Ok(())
    }

    #[test]
    fn streaming_rejects_revised_finish_and_late_content() -> Result<()> {
        let mut c = Capture::default();
        c.push(r#"data: {"choices":[{"finish_reason":"length"}]}"#, 1.)?;
        let revised = r#"data: {"choices":[{"finish_reason":"stop"}]}"#;
        let late = r#"data: {"choices":[{"delta":{"content":"x"}}]}"#;
        assert!(c.push(revised, 2.).is_err());
        assert!(c.push(late, 3.).is_err());
        assert_eq!(c.finish.as_deref(), Some("length"));
        assert!(c.answer.is_empty());
        Ok(())
    }

    #[test]
    fn strata_control_keeps_split_usage_and_native_timings() -> Result<()> {
        let mut c = Capture::default();
        c.push(": keep-alive", 1.)?;
        c.push(r#"data: {"choices":[{"delta":{"role":"assistant"}}]}"#, 2.)?;
        c.push(
            r#"data: {"choices":[{"delta":{"reasoning_content":"interno"}}]}"#,
            4.,
        )?;
        c.push(r#"data: {"choices":[{"delta":{"content":"B"}}]}"#, 12.)?;
        c.push(r#"data: {"choices":[{"delta":{},"finish_reason":"stop"}],"timings":{"cache_n":3,"prompt_n":9,"prompt_ms":3,"prompt_per_second":3000,"predicted_n":3,"predicted_ms":12,"predicted_per_second":250,"draft_n":2,"draft_n_accepted":1}}"#, 16.)?;
        c.push(r#"data: {"choices":[],"usage":{"prompt_tokens":12,"completion_tokens":3,"total_tokens":15,"prompt_tokens_details":{"cached_tokens":3},"completion_tokens_details":{"reasoning_tokens":1}}}"#, 17.)?;
        c.push("data: [DONE]", 18.)?;
        let row = result_row(&c, "qwen-local-low", &plan("q53")?[0], 18., true, false)?;
        assert_eq!(row["ttft"], 4.);
        assert_eq!(row["visible_ms"], 12.);
        assert_eq!(row["tokens"], 3);
        assert_eq!(row["prompt_tokens"], 12);
        assert_eq!(row["reasoning_tokens"], 1);
        assert!(row["visible_tokens"].is_null());
        assert_eq!(row["cache_n"], 3);
        assert_eq!(row["decode"], 250.);
        assert_eq!(row["prefill"], 3000.);
        assert_eq!(row["draft_n"], 2);
        assert_eq!(row["draft_n_accepted"], 1);
        assert!(!row.to_string().contains("interno"));
        Ok(())
    }

    #[test]
    fn reasoning_only_is_not_a_visible_answer() -> Result<()> {
        let mut c = Capture::default();
        c.push(r#"data: {"choices":[{"delta":{"reasoning_content":"secreto"},"finish_reason":"length"}],"usage":{"completion_tokens":48,"private":"secreto"}}"#, 8.)?;
        c.push("data: [DONE]", 12.)?;
        let row = result_row(&c, "low", &plan("main")?[0], 12., false, false)?;
        assert_eq!(row["reason_chars"], 7);
        assert_eq!(row["ttft"], 8.);
        assert_eq!(row["answer"], "");
        assert!(!row.to_string().contains("secreto"));
        for key in [
            "score",
            "visible_ms",
            "cache_n",
            "draft_n",
            "draft_n_accepted",
            "decode",
            "prefill",
            "visible_tokens",
            "retokenized_visible_tokens",
            "reasoning_tokens",
            "prompt_tokens",
        ] {
            assert!(row.get(key).is_some_and(Value::is_null), "{key}");
        }
        Ok(())
    }

    #[test]
    fn omlx_usage_and_redacted_output_preserve_strict_scoring() -> Result<()> {
        let mut c = Capture::default();
        c.push(r#"data: {"choices":[{"delta":{"content":" "}}]}"#, 2.)?;
        c.push(
            r#"data: {"choices":[{"delta":{"content":"90"},"finish_reason":"stop"}]}"#,
            10.,
        )?;
        c.push(r#"data: {"choices":[],"usage":{"prompt_tokens":9,"completion_tokens":4,"prompt_tokens_details":{"cached_tokens":0},"completion_tokens_details":{"reasoning_tokens":0},"generation_tokens_per_second":12.5,"prompt_tokens_per_second":130.0}}"#, 23.)?;
        c.push("data: [DONE]", 25.)?;
        let job = &plan("check")?[1];
        let row = result_row(&c, "qwen-omlx", job, 25., true, false)?;
        for field in ["answer", "usage", "timings"] {
            assert!(row.get(field).is_none());
        }
        assert_eq!(row["answer_hash"], hash(b" 90"));
        assert_eq!(row["score"], true);
        assert_eq!(row["ttft"], 2.);
        assert_eq!(row["visible_ms"], 10.);
        assert_eq!(row["decode"], 12.5);
        assert_eq!(row["prefill"], 130.);
        assert_eq!(row["e2e"], 160.);
        assert_eq!(row["cache_n"], 0);
        assert_eq!(row["reasoning_tokens"], 0);
        assert_eq!(row["prompt_tokens"], 9);
        c.finish = Some("length".to_owned());
        assert_eq!(
            result_row(&c, "qwen-omlx", job, 25., true, false)?["score"],
            false
        );
        Ok(())
    }

    #[test]
    fn llama_counters_reject_inconsistent_or_incomplete_streams() -> Result<()> {
        let mut c = Capture::default();
        c.push(r#"data: {"choices":[{"delta":{"content":"texto"},"finish_reason":"length"}],"usage":{"completion_tokens":48,"prompt_tokens_details":{"cached_tokens":2}},"timings":{"cache_n":2,"draft_n":14,"draft_n_accepted":9,"predicted_per_second":7.5,"prompt_per_second":32}}"#, 18.)?;
        let job = &plan("main")?[0];
        let row = |cap: &Capture| result_row(cap, "low", job, 30., true, false);
        assert!(row(&c).is_err());
        c.push("data: [DONE]", 26.)?;
        let result = row(&c)?;
        assert_eq!(result["draft_n"], 14);
        assert_eq!(result["draft_n_accepted"], 9);
        assert_eq!(result["cache_n"], 2);
        assert_eq!(result["decode"], 7.5);
        assert_eq!(result["prefill"], 32.);
        c.usage["completion_tokens_details"] = json!({"reasoning_tokens":31, "visible_tokens":18});
        assert!(row(&c).is_err());
        c.usage["completion_tokens_details"]["visible_tokens"] = json!(17);
        assert!(row(&c).is_ok());
        c.timings["cache_n"] = json!(0);
        assert!(row(&c).is_err());
        c.timings["cache_n"] = json!(2);
        c.timings["draft_n_accepted"] = json!(15);
        assert!(row(&c).is_err());
        c.timings["draft_n_accepted"] = json!(9);
        c.answer = "<think>segredo".into();
        assert!(row(&c).is_err());
        Ok(())
    }

    #[test]
    fn windows_rows_match_hashes_and_token_limits() -> Result<()> {
        for (name, data) in [
            ("probe", include_str!("../../mac/windows-auto.jsonl")),
            ("probe", include_str!("../../mac/windows-auto2.jsonl")),
            ("probe", include_str!("../../mac/windows-adaptive.jsonl")),
            ("probe", include_str!("../../mac/windows-adaptive2.jsonl")),
            ("main", include_str!("../../mac/windows-muse-main.jsonl")),
            ("main", include_str!("../../mac/windows-qwen-main.jsonl")),
            ("main", include_str!("../../mac/windows-qwen-low.jsonl")),
        ] {
            let jobs = plan(name)?;
            assert_eq!(jobs.len(), data.lines().count());
            for ((id, prompt, n), line) in jobs.iter().zip(data.lines()) {
                let row: Value = serde_json::from_str(line)?;
                assert_eq!(row["id"], *id);
                assert_eq!(row["limit"], *n);
                assert_eq!(row["prompt_hash"], hash(prompt.as_bytes()));
            }
        }
        Ok(())
    }

    #[test]
    fn mac_suite_matches_windows_prompts_and_limits() {
        let suite: Value = serde_json::from_str(include_str!("../../mac/suite.json")).unwrap();
        let plans = suite.as_object().unwrap();
        assert!(plans.contains_key("main") && plans.contains_key("probe"));
        for (name, expected) in plans {
            let actual: Vec<_> = plan(name)
                .unwrap()
                .into_iter()
                .map(|(id, prompt, limit)| json!({"id":id,"prompt":prompt,"max_tokens":limit}))
                .collect();
            assert_eq!(Value::Array(actual), *expected, "{name}");
        }
    }

    #[test]
    fn corpus() {
        assert_eq!(plan("main").unwrap().len(), 25);
        for (suite, prefix) in [("visible", "long-"), ("visible-short", "short-")] {
            let expanded = plan(suite).unwrap();
            let reference = plan("main").unwrap();
            assert_eq!(expanded.len(), 6);
            for (id, prompt, cap) in &expanded[1..] {
                assert!(id.starts_with(prefix));
                assert_eq!(*cap, 512);
                assert!(reference
                    .iter()
                    .any(|j| (&j.0, &j.1, j.2) == (id, prompt, 128)));
            }
        }
        assert_eq!(plan("practical").unwrap().len(), 15);
        assert_eq!(plan("json60").unwrap().len(), 4);
        assert!(!valid_list("[]", 10));
    }
}
