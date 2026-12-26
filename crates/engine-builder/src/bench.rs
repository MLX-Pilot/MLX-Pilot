//! Fixed benchmark corpus, NDJSON measurements and pairwise comparison.
//! Mirrors scripts/strata-profile-{probe,bench}.mjs, with five trials per main group.

use anyhow::{bail, ensure, Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fmt::Write;
use std::time::{Duration, Instant};
use unicode_normalization::UnicodeNormalization;

const DEFAULT: &str = "In one short paragraph, explain why local inference tools measure prompt processing and answer generation separately.";
const INSTRUCTION: &str = "Redija em português um plano de no mínimo 400 palavras sobre a manutenção preventiva da frota. Inclua calendário, prioridades, responsáveis e exemplos.";
const LABELS: [&str; 5] = ["Alfa", "Bravo", "Cobre", "Delta", "Eco"];
const QUESTIONS: [(&str, &str); 8] = [
    ("Calcule 48 + 7 × 6. Responda somente com o número inteiro.", "90"),
    ("Há 8 caixas de 12 peças. Retiram-se 17 peças. Quantas sobram? Responda só com o inteiro.", "79"),
    ("Em Python 3, o que imprime print(sum(range(2, 11, 3)))? Responda só com o inteiro.", "15"),
    ("Em JavaScript, o que imprime console.log([4, 9, 2].map(x => x + 1)[1])? Responda só com o inteiro.", "10"),
    ("Qual é o plural de cidadão? Responda somente com a palavra no plural.", "cidadãos"),
    ("Complete a frase com falta ou faltam. “___ duas semanas para a viagem.” Escreva apenas o verbo.", "faltam"),
    ("Pedido 4827, protocolo 2295, rastreio 4971, nota fiscal 4891. Escreva só o número de rastreio.", "4971"),
    ("A aula das 19h seria na sala Azul. A coordenação mudou a aula para a sala Verde. Responda só com a cor da sala final.", "verde"),
];
const PRODUCTS: &str = "Liste em JSON 60 produtos diferentes com campos id, nome, estoque e preco. Não use abreviações nem reticências.";
const LISTS: [(&str, &str); 3] = [
    ("json", ""),
    ("loja", "Papelaria. "),
    ("tools", "Ferramentas. "),
];
const PURCHASE: &str = "No módulo de compras, escolha um único fornecedor para entregar 12 peças em até 4 dias. Descarte ofertas sem estoque suficiente ou fora do prazo. Escolha o menor preço unitário e, em caso de empate, o menor prazo. Ofertas (código, estoque, preço unitário em reais, prazo em dias): 101, 20, 10, 4; 202, 12, 10, 2; 303, 11, 8, 1; 404, 20, 7, 5. Responda somente com o código do fornecedor.";
const PURCHASE_ANSWER: &str = "202";
const MORE: [(&str, &str, u32); 4] = [
    ("code", "Write a Python module with detailed comments that implements a transaction ledger, a CSV importer, and unit tests. Write at least 500 words of code.", 1024),
    ("prosa", "Explique em português como se formam auroras polares. Use pelo menos 500 palavras e um exemplo de observação no hemisfério sul.", 1024),
    ("novo", "Elabore um manual de pelo menos 900 palavras sobre a montagem de uma pequena estufa automatizada com materiais reciclados.", 512),
    ("extenso", "Escreva um guia com pelo menos 3000 palavras em português sobre redes de sensores e exemplos de medições.", 2048),
];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Suite {
    Probe,
    Full,
    Runtime,
    Extended,
    Drafting,
}

#[derive(Debug, Clone)]
pub struct Case {
    pub id: String,
    pub group: String,
    pub prompt: String,
    pub max_tokens: u32,
    expected: Option<&'static str>,
}

impl Case {
    /// Grade visible text using the same rules for live and offline measurements.
    /// Throughput-only prompts have no reference answer.
    pub fn grade(&self, answer: &str) -> Option<bool> {
        if LISTS.iter().any(|(g, _)| *g == self.group) {
            Some(products_valid(answer))
        } else {
            self.expected.map(|expected| correct(answer, expected))
        }
    }

    fn messages(&self) -> Value {
        let user = json!({"role":"user", "content":self.prompt});
        if self.group == "continuation" {
            json!([
                {"role":"user", "content":PURCHASE},
                {"role":"assistant", "content":PURCHASE_ANSWER},
                user
            ])
        } else {
            json!([user])
        }
    }

    fn prompt_hash(&self) -> String {
        if self.group == "continuation" {
            sha256(&self.messages().to_string())
        } else {
            sha256(&self.prompt)
        }
    }
}

fn fleet(i: usize, count: usize) -> String {
    let label = LABELS[i];
    let mut text = format!("{label}\nUse os dados a seguir como referência.\n");
    for n in 1..=count {
        writeln!(
            text,
            "Frota {label} / veículo {n:03} / quilometragem {} / dias sem revisão {}.",
            12000 + 17 * n + 7 * i,
            n % 67
        )
        .unwrap();
    }
    text.push_str(INSTRUCTION);
    text
}

pub fn cases(suite: Suite) -> Vec<Case> {
    let mut cases = Vec::new();
    let mut add = |group: &str, i, prompt, max_tokens, expected| {
        cases.push(Case {
            group: group.into(),
            id: format!("{group}-{i}"),
            prompt,
            max_tokens,
            expected,
        });
    };
    add("warmup", 0, DEFAULT.into(), 64, None);
    if suite != Suite::Drafting {
        for i in 0..5 {
            add("repeat", i, DEFAULT.into(), 64, None);
        }
        for (i, label) in LABELS.iter().enumerate() {
            add("short", i, format!("{label}: {INSTRUCTION}"), 128, None);
            add("long", i, fleet(i, 94), 128, None);
        }
        for (i, (question, expected)) in QUESTIONS.iter().enumerate() {
            add("quality", i, (*question).into(), 32, Some(*expected));
        }
    }
    for i in 0..5 {
        match suite {
            Suite::Probe => break,
            Suite::Full | Suite::Runtime | Suite::Drafting => {
                if suite != Suite::Drafting {
                    for (group, prefix) in LISTS {
                        add(group, i, format!("{prefix}{PRODUCTS}"), 3072, None);
                    }
                }
                // Alternate prompts so Strata cannot reuse the previous active prefix.
                for (group, text, limit) in MORE {
                    if suite != Suite::Drafting || matches!(group, "novo" | "extenso") {
                        add(group, i, text.into(), limit, None);
                    }
                }
            }
            Suite::Extended => add("extended", i, fleet(i, 204), 512, None),
        }
    }
    if suite == Suite::Runtime {
        add("rp", 0, PURCHASE.into(), 32, Some(PURCHASE_ANSWER));
        add(
            "continuation",
            0,
            "O prazo máximo passou para 5 dias. Mantenha as ofertas e as demais regras. Responda somente com o novo código.".into(),
            32,
            Some("404"),
        );
    }
    cases
}

/// Include the two business decisions in screening, before the longer JSON runs.
pub fn runtime_probe() -> Vec<Case> {
    let mut probe = cases(Suite::Probe);
    probe.extend(
        cases(Suite::Runtime)
            .into_iter()
            .filter(|c| matches!(c.group.as_str(), "rp" | "continuation")),
    );
    probe
}

/// Historical 20-request probe followed by the three product lists, in the original order.
pub fn cases_historical() -> Vec<Case> {
    cases(Suite::Full)
        .into_iter()
        .filter(|c| !matches!(c.id.as_str(), "repeat-3" | "repeat-4" | "long-3" | "long-4"))
        .take(23)
        .collect()
}

pub fn profile_with(profile: &Value, prefill: &str, reserve_mib: u32) -> Result<Value> {
    ensure!(
        matches!(prefill, "256" | "512" | "1024" | "4096" | "auto")
            && matches!(reserve_mib, 1024 | 1536),
        "Unsupported prefill or reserve"
    );
    let mut candidate = profile.clone();
    let fields = candidate
        .as_object_mut()
        .context("Expected a Strata profile")?;
    let args = fields
        .entry("user_args")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .context("Expected a user_args array")?;
    ensure!(
        args.iter().all(Value::is_string),
        "Expected string arguments"
    );
    for (flag, value) in [
        ("--prefill", prefill),
        ("--vram-reserve-mib", &reserve_mib.to_string()),
    ] {
        let inline = format!("{flag}=");
        ensure!(
            !args
                .iter()
                .any(|v| v.as_str().is_some_and(|s| s.starts_with(&inline))),
            "Inline {flag} is ambiguous"
        );
        if let Some(i) = args.iter().position(|v| v == flag) {
            ensure!(!args[i + 1..].iter().any(|v| v == flag), "Duplicate {flag}");
            let old = args
                .get(i + 1)
                .and_then(Value::as_str)
                .context("Missing flag value")?;
            ensure!(
                old == "auto" || (!old.is_empty() && old.bytes().all(|b| b.is_ascii_digit())),
                "Invalid {flag}"
            );
            args[i + 1] = json!(value);
        } else {
            args.extend([json!(flag), json!(value)]);
        }
    }
    Ok(candidate)
}

/// Strata sizes its parked conversation cache from available RAM. Keep only the
/// active prefix so that nonconsecutive repetitions measure fresh prefill.
pub fn disable_parking(profile: &mut Value) -> Result<()> {
    let flag = "--conversation-cache-mib";
    let args = profile
        .as_object_mut()
        .context("Invalid profile")?
        .entry("user_args")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .context("Invalid user_args")?;
    ensure!(
        !args.iter().any(|a| a
            .as_str()
            .is_none_or(|s| s.starts_with("--conversation-cache-mib="))),
        "Ambiguous parked cache arguments"
    );
    if let Some(i) = args.iter().position(|a| a == flag) {
        ensure!(
            args[i + 1..].iter().all(|a| a != flag)
                && args
                    .get(i + 1)
                    .and_then(Value::as_str)
                    .is_some_and(|v| v.parse::<u64>().is_ok()),
            "Invalid conversation cache flag"
        );
        args[i + 1] = json!("0");
    } else {
        args.extend([json!(flag), json!("0")]);
    }
    Ok(())
}

fn unfence(text: &str) -> &str {
    let text = text.trim();
    if let Some((tag, rest)) = text.strip_prefix("```").and_then(|s| s.split_once('\n')) {
        if tag
            .trim_end()
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            if let Some(inner) = rest.strip_suffix("\n```") {
                return inner.trim();
            }
        }
    }
    text
}

fn correct(answer: &str, expected: &str) -> bool {
    let answer = answer.nfc().collect::<String>().to_lowercase();
    let mut text = answer.trim();
    text = text
        .strip_suffix("<|im_end|>")
        .or_else(|| text.strip_suffix("<|endoftext|>"))
        .unwrap_or(text);
    text = unfence(text);
    text = text.strip_suffix('.').unwrap_or(text).trim();
    for marker in ["**", "*", "__", "`"] {
        if let Some(inner) = text
            .strip_prefix(marker)
            .and_then(|s| s.strip_suffix(marker))
        {
            text = inner.trim();
            break;
        }
    }
    text.strip_suffix('.').unwrap_or(text).trim() == expected
}

fn products_valid(answer: &str) -> bool {
    let Ok(rows) = serde_json::from_str::<Vec<Value>>(unfence(answer)) else {
        return false;
    };
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    rows.len() == 60
        && rows.iter().all(|row| {
            row.as_object().is_some_and(|o| o.len() == 4)
                && row["id"].as_u64().is_some_and(|id| ids.insert(id))
                && row["nome"].as_str().is_some_and(|name| {
                    !name.trim().is_empty() && names.insert(name.trim().to_lowercase())
                })
                && row["estoque"].is_u64()
                && row["preco"].as_f64().is_some_and(|price| price >= 0.0)
        })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sample {
    pub id: String,
    pub group: String,
    pub prompt_hash: String,
    pub hash: String,
    pub max_tokens: u32,
    pub prompt: u64,
    pub cached: u64,
    pub tokens: u64,
    pub decode: f64,
    pub prefill: Option<f64>,
    pub decode_ms: f64,
    pub prefill_ms: Option<f64>,
    pub ttft: f64,
    pub total: f64,
    pub e2e: f64,
    pub drafts: Option<u64>,
    pub accepted: Option<u64>,
    pub ok: Option<bool>,
}

/// Hash the exact UTF-8 text before any answer normalization.
pub fn sha256(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

#[derive(Default)]
struct Capture {
    answer: String,
    ttft: Option<f64>,
}

impl Capture {
    fn event(&mut self, line: &[u8], elapsed: f64, case: &Case) -> Result<Option<Sample>> {
        if line.iter().all(u8::is_ascii_whitespace) {
            return Ok(None);
        }
        let event: Value = serde_json::from_slice(line)?;
        match event["event"].as_str() {
            Some("error") => bail!("Strata failed during {}", case.id),
            Some("answer_delta") => {
                let delta = event["delta"].as_str().context("Missing answer delta")?;
                if !delta.trim().is_empty() {
                    self.ttft.get_or_insert(elapsed);
                }
                ensure!(
                    self.answer.len() + delta.len() <= 1024 * 1024,
                    "Benchmark answer too large"
                );
                self.answer.push_str(delta);
            }
            Some("done") => {
                let ttft = self.ttft.context("Missing benchmark answer")?;
                let tokens = event["completion_tokens"]
                    .as_u64()
                    .context("Missing output token count")?;
                let row = Sample {
                    id: case.id.clone(),
                    group: case.group.clone(),
                    prompt_hash: case.prompt_hash(),
                    hash: sha256(&self.answer),
                    max_tokens: case.max_tokens,
                    prompt: event["prompt_tokens"]
                        .as_u64()
                        .context("Missing input token count")?,
                    cached: event["cached_prompt_tokens"]
                        .as_u64()
                        .context("Missing cache counter")?,
                    tokens,
                    decode: event["generation_tps"]
                        .as_f64()
                        .context("Missing decode rate")?,
                    prefill: event["prompt_tps"].as_f64(),
                    decode_ms: event["decode_duration_ms"]
                        .as_f64()
                        .context("Missing decode duration")?,
                    prefill_ms: event["prefill_duration_ms"].as_f64(),
                    ttft,
                    total: elapsed,
                    e2e: tokens as f64 * 1000.0 / elapsed,
                    drafts: event["draft_tokens"].as_u64(),
                    accepted: event["accepted_draft_tokens"].as_u64(),
                    ok: case.grade(&self.answer),
                };
                row.validate()?;
                return Ok(Some(row));
            }
            Some("thinking_delta")
                if event["delta"]
                    .as_str()
                    .is_some_and(|s| !s.trim().is_empty()) =>
            {
                bail!("Unexpected thinking mode")
            }
            _ => {}
        }
        Ok(None)
    }
}

impl Sample {
    fn validate(&self) -> Result<()> {
        let fixed = matches!(
            self.group.as_str(),
            "warmup" | "short" | "long" | "repeat" | "novo" | "extenso" | "extended"
        );
        ensure!(
            self.prompt > 0
                && self.cached <= self.prompt
                && match self.group.as_str() {
                    "continuation" => self.cached > 0,
                    "repeat" => true,
                    _ => self.cached == 0,
                },
            "Unexpected cache usage in {}",
            self.id
        );
        ensure!(
            self.tokens > 0
                && self.tokens <= u64::from(self.max_tokens)
                && (!fixed || self.tokens == u64::from(self.max_tokens)),
            "Invalid output length in {}",
            self.id
        );
        ensure!(
            self.ttft > 0.0
                && self.total.is_finite()
                && self.total >= self.ttft
                && self.decode > 0.0
                && self.decode.is_finite()
                && self.decode_ms > 0.0
                && (self.tokens as f64 * 1000.0 / self.decode_ms / self.decode - 1.0).abs() <= 0.05,
            "Inconsistent timings in {}",
            self.id
        );
        ensure!(
            self.drafts.is_some() == self.accepted.is_some() && self.accepted <= self.drafts,
            "Invalid drafting counters in {}",
            self.id
        );
        let capacity = if self.group == "extended" { 8192 } else { 4096 };
        ensure!(
            self.prompt
                .checked_add(self.tokens)
                .is_some_and(|n| n <= capacity)
                && (self.group != "extended" || self.prompt > 4096),
            "Workload outside expected context in {}",
            self.id
        );
        ensure!(
            self.hash.len() == 64
                && self.hash.bytes().all(|b| b.is_ascii_hexdigit())
                && self.hash != sha256(""),
            "Invalid answer digest in {}",
            self.id
        );
        Ok(())
    }
}

/// The caller owns the loopback client, including its internal credentials and no-redirect policy.
pub async fn measure(client: &Client, daemon: &str, model: &str, case: &Case) -> Result<Sample> {
    let mut url = reqwest::Url::parse(daemon)?;
    ensure!(
        url.scheme() == "http"
            && matches!(url.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"))
            && url.username().is_empty()
            && url.password().is_none()
            && url.path() == "/"
            && url.query().is_none()
            && url.fragment().is_none(),
        "Expected a loopback daemon origin"
    );
    url.set_path("/chat/stream");
    let model_id = format!(
        "strata::{}",
        model.strip_prefix("strata::").unwrap_or(model)
    );
    let payload = json!({
        "model_id": model_id,
        "messages": case.messages(),
        "options": { "temperature": 0, "max_tokens": case.max_tokens, "thinking": false }
    });
    let started = Instant::now();
    let mut response = client
        .post(url)
        .timeout(Duration::from_secs(900))
        .json(&payload)
        .send()
        .await?
        .error_for_status()?;
    ensure!(
        response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.starts_with("application/x-ndjson")),
        "Expected the daemon NDJSON chat stream"
    );
    let mut buf = Vec::new();
    let mut capture = Capture::default();
    while let Some(bytes) = response.chunk().await? {
        for part in bytes.split_inclusive(|b| *b == b'\n') {
            ensure!(
                buf.len() + part.len() <= 1024 * 1024,
                "Benchmark stream event too large"
            );
            buf.extend_from_slice(part);
            if part.ends_with(b"\n") {
                if let Some(row) =
                    capture.event(&buf, started.elapsed().as_secs_f64() * 1000.0, case)?
                {
                    return Ok(row);
                }
                buf.clear();
            }
        }
    }
    capture
        .event(&buf, started.elapsed().as_secs_f64() * 1000.0, case)?
        .context("Chat stream closed without completion")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Summary {
    pub n: usize,
    pub decode: f64,
    pub prefill: Option<f64>,
    pub ttft: f64,
    pub total: f64,
    pub e2e: f64,
    pub decode_p95: f64,
    pub ttft_p95: f64,
    pub total_p95: f64,
    pub acceptance: Option<f64>,
    pub correct: usize,
    pub graded: usize,
    pub new_tokens: u64,
    pub cached_tokens: u64,
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    let i = values.len() / 2;
    if values.len().is_multiple_of(2) {
        (values[i - 1] + values[i]) * 0.5
    } else {
        values[i]
    }
}

fn summarize_group(rows: &[&Sample]) -> Summary {
    let p50 = |metric: fn(&Sample) -> f64| median(rows.iter().map(|s| metric(s)).collect());
    let p95 = |metric: fn(&Sample) -> f64| {
        let mut values: Vec<_> = rows.iter().map(|s| metric(s)).collect();
        values.sort_by(f64::total_cmp);
        values[(95 * values.len()).div_ceil(100) - 1]
    };
    let drafts: u64 = rows.iter().filter_map(|s| s.drafts).sum();
    let accepted: u64 = rows.iter().filter_map(|s| s.accepted).sum();
    Summary {
        n: rows.len(),
        decode: p50(|s| s.decode),
        prefill: rows
            .iter()
            .map(|s| s.prefill)
            .collect::<Option<Vec<_>>>()
            .map(median),
        ttft: p50(|s| s.ttft),
        total: p50(|s| s.total),
        e2e: p50(|s| s.e2e),
        decode_p95: p95(|s| s.decode),
        ttft_p95: p95(|s| s.ttft),
        total_p95: p95(|s| s.total),
        acceptance: (drafts > 0).then(|| accepted as f64 / drafts as f64),
        correct: rows.iter().filter(|s| s.ok == Some(true)).count(),
        graded: rows.iter().filter(|s| s.ok.is_some()).count(),
        new_tokens: rows.iter().map(|s| s.tokens).sum(),
        cached_tokens: rows.iter().map(|s| s.cached).sum(),
    }
}

pub fn summarize(samples: &[Sample]) -> BTreeMap<String, Summary> {
    let mut groups: BTreeMap<&str, Vec<&Sample>> = BTreeMap::new();
    for sample in samples.iter().filter(|s| s.group != "warmup") {
        groups.entry(&sample.group).or_default().push(sample);
        if LISTS.iter().any(|(g, _)| *g == sample.group) {
            groups.entry("json60").or_default().push(sample);
        }
    }
    groups
        .into_iter()
        .map(|(name, rows)| (name.to_owned(), summarize_group(&rows)))
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comparison {
    /// Geometric mean of the two primary decode ratios (candidate / baseline).
    pub speedup: f64,
    /// Geometric mean of the corresponding wall-time ratios (baseline / candidate).
    pub total_speedup: f64,
    /// Native module promotion also requires the executable's numerical audit.
    pub eligible: bool,
    pub reasons: Vec<String>,
    pub changed_answers: Vec<String>,
    pub unstable_reference: Vec<String>,
}

fn check_corpus(base: &[Sample], run: &[Sample], expected: &[Case]) -> Result<()> {
    ensure!(
        base.len() == run.len() && base.len() == expected.len(),
        "Incomplete benchmark"
    );
    for ((a, b), case) in base.iter().zip(run).zip(expected) {
        a.validate()?;
        b.validate()?;
        ensure!(
            a.id == case.id
                && b.id == a.id
                && a.group == case.group
                && b.group == a.group
                && a.max_tokens == case.max_tokens
                && b.max_tokens == a.max_tokens
                && a.prompt_hash == case.prompt_hash()
                && b.prompt_hash == a.prompt_hash
                && a.prompt == b.prompt
                && a.cached == b.cached,
            "Different workloads at {}",
            case.id
        );
        let graded = case.expected.is_some() || LISTS.iter().any(|(name, _)| *name == case.group);
        ensure!(
            a.ok.is_some() == graded && b.ok.is_some() == graded,
            "Missing grades at {}",
            case.id
        );
    }
    Ok(())
}

pub fn compare(base: &[Sample], run: &[Sample]) -> Result<Comparison> {
    let expected = match base.len() {
        23 => cases_historical(),
        24 => cases(Suite::Probe),
        26 => runtime_probe(),
        59 => cases(Suite::Full),
        61 => cases(Suite::Runtime),
        29 => cases(Suite::Extended),
        _ => bail!("Unexpected benchmark size"),
    };
    check_corpus(base, run, &expected)?;
    let mut reasons = vec![];
    let mut changed_answers = vec![];
    let mut unstable_reference = vec![];
    let mut first_hash = BTreeMap::new();
    for (a, b) in base.iter().zip(run).filter(|(s, _)| s.group != "warmup") {
        if (a.ok == Some(true) || matches!(a.group.as_str(), "rp" | "continuation"))
            && b.ok != Some(true)
        {
            reasons.push(a.id.clone());
        }
        if a.hash != b.hash {
            changed_answers.push(a.id.clone());
        }
        if *first_hash.entry(&a.prompt_hash).or_insert(&a.hash) != &a.hash {
            unstable_reference.push(a.id.clone());
        }
    }
    let (before, after) = (summarize(base), summarize(run));
    if before["quality"].correct == 0 {
        reasons.push("no-quality-baseline".into());
    }
    if after.get("json60").is_some_and(|s| s.correct != s.n) {
        reasons.push("invalid-products".into());
    }
    // A different ungraded output cannot be certified by the business and JSON checks.
    if before.contains_key("rp")
        && base
            .iter()
            .zip(run)
            .any(|(a, b)| a.group != "warmup" && a.ok.is_none() && a.hash != b.hash)
    {
        reasons.push("changed-answers".into());
    }
    let (speedup, total_speedup) = compare_rates(&before, &after, ["short", "long"], &mut reasons)?;
    Ok(Comparison {
        speedup,
        total_speedup,
        eligible: reasons.is_empty(),
        reasons,
        changed_answers,
        unstable_reference,
    })
}

fn compare_rates(
    before: &BTreeMap<String, Summary>,
    after: &BTreeMap<String, Summary>,
    groups: [&str; 2],
    reasons: &mut Vec<String>,
) -> Result<(f64, f64)> {
    let mut ratio = 1.0;
    let mut time = 1.0;
    for group in groups {
        let (a, b) = (&before[group], &after[group]);
        let decode = b.decode / a.decode;
        let total = b.total / a.total;
        ratio *= decode;
        time *= total;
        if decode < 0.97 {
            reasons.push(format!("{group}-decode"));
        }
        if b.ttft / a.ttft > 1.10 {
            reasons.push(format!("{group}-ttft"));
        }
        if total > 1.10 {
            reasons.push(format!("{group}-total"));
        }
    }
    let (speedup, time_ratio) = (ratio.sqrt(), time.sqrt());
    ensure!(
        speedup.is_finite() && time_ratio.is_finite() && time_ratio.recip().is_finite(),
        "Invalid benchmark score"
    );
    if time_ratio > 0.98 + f64::EPSILON
        && (speedup + f64::EPSILON < 1.02 || time_ratio > 1.03 + f64::EPSILON)
    {
        reasons.push("no-measurable-gain".into());
    }
    Ok((speedup, time_ratio.recip()))
}

/// Compare an explicit MTP or DFlash2 run with drafting disabled on the same engine.
/// The caller verifies the effective modes, fingerprint and generation of each session.
pub fn compare_drafting(off: &[Sample], candidate: &[Sample]) -> Result<Comparison> {
    check_corpus(off, candidate, &cases(Suite::Drafting))?;
    let mut changed_answers = Vec::new();
    let mut unstable_reference = Vec::new();
    let mut unstable_candidate = false;
    let mut first = BTreeMap::new();
    for (a, b) in off.iter().zip(candidate) {
        ensure!(
            a.drafts.unwrap_or(0) == 0
                && b.drafts
                    .is_some_and(|n| n > 0 && n < 1 << f64::MANTISSA_DIGITS),
            "Unexpected drafting counters at {}",
            a.id
        );
        let (start_a, start_b) = *first.entry(&a.group).or_insert((a, b));
        ensure!(
            a.prompt == start_a.prompt,
            "Input length changed at {}",
            a.id
        );
        if a.hash != b.hash {
            changed_answers.push(a.id.clone());
        }
        if a.hash != start_a.hash {
            unstable_reference.push(a.id.clone());
        }
        unstable_candidate |= b.hash != start_b.hash;
    }
    let mut reasons = Vec::new();
    if !changed_answers.is_empty() {
        reasons.push("changed-answers".into());
    }
    if !unstable_reference.is_empty() {
        reasons.push("unstable-reference".into());
    }
    if unstable_candidate {
        reasons.push("unstable-candidate".into());
    }
    let (speedup, total_speedup) = compare_rates(
        &summarize(off),
        &summarize(candidate),
        ["novo", "extenso"],
        &mut reasons,
    )?;
    Ok(Comparison {
        speedup,
        total_speedup,
        eligible: reasons.is_empty(),
        reasons,
        changed_answers,
        unstable_reference,
    })
}

#[cfg(test)]
#[path = "bench_tests.rs"]
mod tests;
