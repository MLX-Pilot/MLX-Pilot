mod quality;
use anyhow::{bail, ensure, Context, Result};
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

fn plan(kind: &str) -> Result<Vec<Job>> {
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
        "visible" => {
            for i in 0..5 {
                out.push(by(&format!("long-{i}"), 512));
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
        if line.trim() == "[DONE]" {
            self.done = true;
            return Ok(());
        }
        let v: Value = serde_json::from_str(line)?;
        ensure!(
            v["error"].is_null(),
            "server error: {}",
            v["error"]["message"]
        );
        let choice = &v["choices"][0];
        for key in ["reasoning_content", "reasoning", "content"] {
            let Some(piece) = choice["delta"][key].as_str().filter(|s| !s.is_empty()) else {
                continue;
            };
            self.first.get_or_insert(ms);
            if key == "content" {
                if !piece.trim().is_empty() {
                    self.visible.get_or_insert(ms);
                }
                self.answer.push_str(piece);
            } else {
                self.reason_chars += piece.chars().count();
            }
        }
        if let Some(reason) = choice["finish_reason"].as_str() {
            self.finish = Some(reason.to_owned())
        }
        for (key, dst) in [("usage", &mut self.usage), ("timings", &mut self.timings)] {
            if let Some(obj) = v[key].as_object() {
                for (k, value) in obj {
                    if !value.is_null() {
                        dst[k] = value.clone();
                    }
                }
            }
        }
        Ok(())
    }
}
async fn call(client: &Client, port: u16, muse: bool, effort: &str, job: &Job) -> Result<Value> {
    let (id, prompt, n) = job;
    let model = if muse {
        "muse"
    } else {
        "qwen4-35b-a3b-gsq-rco-q3_k"
    };
    let mut payload = json!({"model":model,"messages":[{"role":"user","content":prompt}],"max_tokens":n,"stream":true,"stream_options":{"include_usage":true},"temperature":0.0});
    if muse {
        payload["cache_prompt"] = json!(false);
        payload["seed"] = json!(42);
        payload["reasoning_effort"] = json!(effort);
    } else if effort == "qwen-low" {
        payload["reasoning_effort"] = json!("low");
    } else {
        payload["chat_template_kwargs"] = json!({"enable_thinking":false});
        payload["reasoning_effort"] = json!("off");
    }
    let mut req = client
        .post(format!("http://127.0.0.1:{port}/v1/chat/completions"))
        .json(&payload);
    if !muse {
        req = req.bearer_auth(env::var("STRATA_API_KEY")?);
    }
    let tic = Instant::now();
    let mut resp = req.send().await?;
    if !resp.status().is_success() {
        bail!(
            "{} {:?}",
            resp.status(),
            resp.text().await?.chars().take(280).collect::<String>()
        )
    }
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
    let u = &cap.usage;
    let t = &cap.timings;
    ensure!(cap.done && cap.finish.is_some(), "Incomplete stream {id}");
    let count = u["completion_tokens"]
        .as_u64()
        .context("missing token count")?;
    ensure!(count > 0, "empty completion");
    let speed = t["predicted_per_second"]
        .as_f64()
        .or_else(|| u["generation_tps"].as_f64());
    let prefill = t["prompt_per_second"]
        .as_f64()
        .or_else(|| u["prompt_tps"].as_f64());
    let is_quality = quality::cases().iter().any(|x| x.0 == id);
    let score = if is_quality {
        Some(quality::score(id, &cap.answer))
    } else if id.starts_with("produtos-") {
        Some(valid_list(&cap.answer, 10))
    } else if *n == 3072 {
        Some(valid_list(&cap.answer, 60))
    } else if id == "quality-0" {
        Some(cap.answer.trim() == "90")
    } else {
        None
    };
    Ok(
        json!({"id":id,"prompt_hash":hash(prompt.as_bytes()),"limit":n,"model":model,"effort":effort,
 "ttft":cap.first,"visible_ms":cap.visible,"reason_chars":cap.reason_chars,"answer":cap.answer,
 "finish":cap.finish,"score":score.map(|s|s&&cap.finish.as_deref()==Some("stop")),
 "total_ms":total,"tokens":count,"decode":speed,"prefill":prefill,"e2e":count as f64*1000./total,
 "usage":cap.usage,"timings":cap.timings}),
    )
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args: Vec<_> = env::args().collect();
    ensure!(args.len() == 5, "port effort|qwen|qwen-low plan file");
    let port = args[1].parse::<u16>()?;
    let effort = &args[2];
    let client = Client::builder()
        .no_proxy()
        .pool_max_idle_per_host(0)
        .redirect(Policy::none())
        .timeout(Duration::from_secs(950))
        .build()?;
    let mut out = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&args[4])?;
    for job in plan(&args[3])? {
        let row = call(
            &client,
            port,
            !matches!(effort.as_str(), "qwen" | "qwen-low"),
            effort,
            &job,
        )
        .await?;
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
        let expanded = plan("visible").unwrap();
        let reference = plan("main").unwrap();
        assert_eq!(expanded.len(), 6);
        for (id, prompt, cap) in &expanded[1..] {
            assert_eq!(*cap, 512);
            assert!(reference
                .iter()
                .any(|j| (&j.0, &j.1, j.2) == (id, prompt, 128)));
        }
        assert_eq!(plan("practical").unwrap().len(), 15);
        assert_eq!(plan("json60").unwrap().len(), 4);
        assert!(!valid_list("[]", 10));
    }
}
