use super::*;

fn fake(suite: Suite, decode: f64) -> Vec<Sample> {
    cases(suite)
        .into_iter()
        .map(|c| {
            let tokens = c.max_tokens as u64;
            let prompt = if c.group == "extended" { 6010 } else { 40 };
            let graded = c.expected.is_some() || LISTS.iter().any(|(name, _)| *name == c.group);
            Sample {
                prompt_hash: c.prompt_hash(),
                cached: if c.group == "continuation" { 30 } else { 0 },
                id: c.id,
                group: c.group,
                hash: sha256("output"),
                max_tokens: c.max_tokens,
                prompt,
                tokens,
                decode,
                prefill: Some(250.0),
                decode_ms: tokens as f64 * 1000.0 / decode,
                prefill_ms: Some(160.),
                ttft: 100.,
                total: 1300.,
                e2e: tokens as f64 / 1.3,
                drafts: Some(24),
                accepted: Some(16),
                ok: graded.then_some(true),
            }
        })
        .collect()
}

#[test]
fn reference_corpus_and_five_trials() {
    let rows = cases_historical();
    assert_eq!(rows.len(), 23);
    assert_eq!(
        rows[20..]
            .iter()
            .map(|c| c.group.as_str())
            .collect::<Vec<_>>(),
        ["json", "loja", "tools"]
    );
    let original = rows[..12]
        .iter()
        .map(|s| s.prompt.as_str())
        .collect::<Vec<_>>()
        .join("\0");
    assert_eq!(
        sha256(&original),
        "d05e4148b2100a0905320a0d72e935f980c8573aea5590cb7317456768889693"
    );
    assert_eq!(json!(Suite::Runtime), "runtime");
    for suite in [Suite::Probe, Suite::Full, Suite::Runtime, Suite::Extended] {
        let sample = fake(suite, 100.);
        let summary = summarize(&sample);
        assert_eq!(summary["quality"].n, 8);
        assert!(!summary.contains_key("warmup"));
        assert!(summary
            .iter()
            .filter(|(k, _)| !matches!(k.as_str(), "json60" | "quality" | "rp" | "continuation"))
            .all(|(_, s)| s.n == 5));
        if matches!(suite, Suite::Full | Suite::Runtime) {
            assert_eq!(sample.len(), if suite == Suite::Runtime { 61 } else { 59 });
            assert_eq!(summary["json60"].correct, 15);
        }
        assert!(compare(&sample, &fake(suite, 105.)).unwrap().eligible);
    }
}

#[test]
fn runtime_requires_correct_purchase_and_cached_follow_up() {
    let corpus = cases(Suite::Runtime);
    let (purchase, follow) = (&corpus[59], &corpus[60]);
    assert_eq!(purchase.expected, Some("202"));
    assert_eq!(follow.expected, Some("404"));
    assert_eq!(
        follow.messages(),
        json!([
            {"role":"user", "content":purchase.prompt},
            {"role":"assistant", "content":"202"},
            {"role":"user", "content":follow.prompt},
        ])
    );
    assert_ne!(follow.prompt_hash(), sha256(&follow.prompt));
    let probe = |speed| {
        let mut rows = fake(Suite::Runtime, speed);
        rows.drain(24..59);
        rows
    };
    let mut run = probe(103.);
    assert_eq!(runtime_probe().len(), 26);
    assert!(compare(&probe(100.), &run).unwrap().eligible);
    run[6].hash = sha256("different text");
    assert_eq!(
        compare(&probe(100.), &run).unwrap().reasons,
        ["changed-answers"]
    );
    for index in [59, 60] {
        let mut base = fake(Suite::Runtime, 100.);
        let mut run = fake(Suite::Runtime, 130.);
        base[index].ok = Some(false);
        run[index].ok = Some(false);
        assert_eq!(
            compare(&base, &run).unwrap().reasons,
            [run[index].id.clone()]
        );
        base[index].cached = u64::from(index == 59);
        run[index].cached = base[index].cached;
        assert!(compare(&base, &run).is_err());
    }
}

#[test]
fn normalize_exact_answers_and_validate_complete_lists() {
    for (answer, (_, key)) in [
        " **90**.<|im_end|>",
        "`79`",
        "```text\n15\n```",
        "10",
        "CIDADÃOS",
        "**Faltam.**",
        "4971",
        "Verde<|endoftext|>",
    ]
    .iter()
    .zip(QUESTIONS)
    {
        assert!(correct(answer, key));
    }
    assert!(!correct("90 ou 91", "90"));
    let mut products: Vec<_> = (1..=60)
        .map(|id| json!({"id":id,"nome":format!("P{id}"),"estoque":0,"preco":0.55}))
        .collect();
    assert!(products_valid(&format!(
        "```json\n{}\n```",
        json!(products)
    )));
    products[2]["id"] = json!(1);
    assert!(!products_valid(&json!(products).to_string()));
    assert!(!products_valid("[]"));
}

#[test]
fn only_change_unambiguous_profile_flags() {
    let original = json!({"user_args":["--prefill","1024","--spec","3"], "drafting":"mtp"});
    let profile = profile_with(&original, "auto", 1024).unwrap();
    assert_eq!(
        profile["user_args"],
        json!([
            "--prefill",
            "auto",
            "--spec",
            "3",
            "--vram-reserve-mib",
            "1024"
        ])
    );
    assert_eq!(profile["drafting"], "mtp");
    assert_eq!(original["user_args"][1], "1024");
    assert_eq!(
        profile_with(&original, "4096", 1024).unwrap()["user_args"][1],
        "4096"
    );
    assert!(profile_with(&original, "2048", 1024).is_err());
    assert!(profile_with(&original, "1024", 1).is_err());
    for args in [
        json!(["--prefill=512"]),
        json!(["--prefill", "256", "--prefill", "512"]),
        json!(["--vram-reserve-mib"]),
        json!(["--prefill", "--spec"]),
        json!([4]),
    ] {
        assert!(profile_with(&json!({"user_args":args}), "256", 1024).is_err());
    }
}

#[test]
fn only_parking_is_disabled_in_private_trial() {
    let mut cfg = json!({"user_args":["--prefill","1024","--conversation-cache-mib","4096"]});
    disable_parking(&mut cfg).unwrap();
    disable_parking(&mut cfg).unwrap();
    assert_eq!(
        cfg["user_args"],
        json!(["--prefill", "1024", "--conversation-cache-mib", "0"])
    );
    let mut empty = json!({});
    disable_parking(&mut empty).unwrap();
    assert_eq!(empty["user_args"], json!(["--conversation-cache-mib", "0"]));
    assert!(
        disable_parking(&mut json!({"user_args":["--conversation-cache-mib","--kv"]})).is_err()
    );
}

#[test]
fn comparison_uses_medians_and_vetoes_regressions() {
    let mut base = fake(Suite::Probe, 100.);
    let mut run = fake(Suite::Probe, 105.);
    run[6].decode = 5.;
    run[6].decode_ms = 25600.;
    let comparison = compare(&base, &run).unwrap();
    assert_eq!(comparison.speedup, 1.05);
    assert!(comparison.eligible);
    assert_eq!(comparison.total_speedup, 1.0);
    let mut fast = fake(Suite::Probe, 150.);
    for s in &mut fast {
        if s.group == "long" {
            s.decode = 96.;
            s.decode_ms = 128000. / 96.;
            s.ttft = 111.;
            s.total = 1500.;
        }
        if s.id == "quality-3" {
            s.ok = Some(false);
        }
    }
    base[2].hash = sha256("other");
    let comparison = compare(&base, &fast).unwrap();
    assert!(comparison.speedup > 1.05);
    assert!(!comparison.eligible);
    assert_eq!(comparison.unstable_reference, ["repeat-1"]);
    assert_eq!(comparison.changed_answers, ["repeat-1"]);
    for reason in ["long-decode", "long-ttft", "long-total", "quality-3"] {
        assert!(comparison.reasons.iter().any(|v| v == reason));
    }
}

#[test]
fn faster_prefill_or_decode_can_win_but_noise_and_regressions_cannot() {
    let base = fake(Suite::Probe, 100.);
    for (decode, total, expected) in [
        (100., 1274., true),
        (100., 1275., false),
        (102., 1339., true),
        (102., 1340., false),
        (101., 1300., false),
        (97., 1200., true),
        (96., 1200., false),
    ] {
        let mut run = fake(Suite::Probe, decode);
        for row in &mut run {
            row.ttft = 50.;
            row.total = total;
        }
        let score = compare(&base, &run).unwrap();
        assert_eq!(score.eligible, expected, "{decode} tok/s, {total} ms");
        assert!((score.total_speedup - 1300. / total).abs() < 1e-12);
    }
    let mut run = base.clone();
    for row in run.iter_mut().filter(|s| s.group == "long") {
        row.total *= 0.55;
        row.ttft *= 0.38;
    }
    assert!(compare(&base, &run).unwrap().eligible);
    run[16].ok = Some(false);
    assert_eq!(compare(&base, &run).unwrap().reasons, ["quality-0"]);
}

#[test]
fn refuse_incomplete_or_inconsistent_comparisons() {
    let base = fake(Suite::Probe, 100.);
    for fault in 0..9 {
        let mut run = fake(Suite::Probe, 120.);
        let row = &mut run[6];
        match fault {
            0 => row.cached = 1,
            1 => row.tokens -= 1,
            2 => row.prompt -= 1,
            3 => row.decode = f64::NAN,
            4 => row.ttft = 0.,
            5 => row.prompt_hash.clear(),
            6 => row.accepted = Some(100),
            7 => row.decode_ms = 1.,
            _ => {
                run.pop();
            }
        }
        assert!(compare(&base, &run).is_err());
    }
}

fn drafting_off() -> Vec<Sample> {
    let mut rows = fake(Suite::Drafting, 100.);
    for row in &mut rows {
        row.drafts = None;
        row.accepted = None;
    }
    rows
}

#[test]
fn drafting_alternates_five_cold_pairs_and_scores_both_lengths() {
    let mut off = drafting_off();
    off[0].drafts = Some(0);
    off[0].accepted = Some(0);
    let mut run = fake(Suite::Drafting, 105.);
    assert_eq!(run.len(), 11);
    assert_eq!(run[0].group, "warmup");
    for [short, long] in run[1..].as_chunks::<2>().0 {
        assert_eq!((short.group.as_str(), short.tokens), ("novo", 512));
        assert_eq!((long.group.as_str(), long.tokens), ("extenso", 2048));
        assert_ne!(short.prompt_hash, long.prompt_hash);
    }
    let summary = summarize(&run);
    assert_eq!(summary.len(), 2);
    assert_eq!(summary["extenso"].n, 5);
    assert!(compare(&off, &run).is_err());
    run[1].decode = 50.;
    run[1].decode_ms = 10240.;
    let result = compare_drafting(&off, &run).unwrap();
    assert_eq!(result.speedup, 1.05);
    assert!(result.eligible);
    for row in &mut run {
        row.decode = if row.group == "novo" { 96. } else { 140. };
        row.decode_ms = row.tokens as f64 * 1000. / row.decode;
        if row.group == "extenso" {
            row.ttft = 111.;
            row.total = 1431.;
        } else {
            row.total = 1200.;
        }
    }
    let result = compare_drafting(&off, &run).unwrap();
    assert!(result.speedup > 1.05);
    assert!(!result.eligible);
    assert_eq!(
        result.reasons,
        ["novo-decode", "extenso-ttft", "extenso-total"]
    );
}

#[test]
fn drafting_compares_total_time_even_with_unchanged_decode() {
    let off = drafting_off();
    let mut run = fake(Suite::Drafting, 100.);
    assert_eq!(
        compare_drafting(&off, &run).unwrap().reasons,
        ["no-measurable-gain"]
    );
    for row in &mut run {
        row.total *= 0.9;
    }
    assert!(compare_drafting(&off, &run).unwrap().eligible);
}

#[test]
fn drafting_reports_divergence_even_when_both_modes_are_equally_unstable() {
    let mut off = drafting_off();
    let mut run = fake(Suite::Drafting, 110.);
    run[3].hash = sha256("different");
    let result = compare_drafting(&off, &run).unwrap();
    assert!(!result.eligible);
    assert_eq!(result.changed_answers, ["novo-1"]);
    assert_eq!(result.reasons, ["changed-answers", "unstable-candidate"]);
    off[3].hash = run[3].hash.clone();
    let result = compare_drafting(&off, &run).unwrap();
    assert!(!result.eligible);
    assert!(result.changed_answers.is_empty());
    assert_eq!(result.unstable_reference, ["novo-1"]);
    assert_eq!(result.reasons, ["unstable-reference", "unstable-candidate"]);
}

#[test]
fn drafting_rejects_invalid_counters_caches_and_input_drift() {
    for fault in 0..10 {
        let mut off = drafting_off();
        let mut run = fake(Suite::Drafting, 110.);
        match fault {
            0 => {
                off[0].drafts = Some(1);
                off[0].accepted = Some(0);
            }
            1 => {
                run[0].drafts = None;
                run[0].accepted = None;
            }
            2 => {
                run[2].drafts = Some(0);
                run[2].accepted = Some(0);
            }
            3 => run[2].cached = 1,
            4 => run[3].tokens -= 1,
            5 => run[4].prompt += 1,
            6 => {
                run[4].prompt += 1;
                off[4].prompt += 1;
            }
            7 => run[5].accepted = Some(25),
            8 => run[5].drafts = Some(u64::MAX),
            _ => run.swap(1, 2),
        }
        assert!(compare_drafting(&off, &run).is_err(), "fault {fault}");
    }
}

#[test]
fn stream_times_use_first_nonempty_answer_and_no_content_is_retained() {
    let mut state = Capture::default();
    let c = &cases(Suite::Probe)[16];
    for (time, delta) in [(2., " "), (7.0, "**90**")] {
        let event = json!({"event":"answer_delta","delta":delta}).to_string();
        assert!(state.event(event.as_bytes(), time, c).unwrap().is_none());
    }
    let done = json!({"event":"done","generation_tps":50.,"prompt_tokens":44,"cached_prompt_tokens":0,"completion_tokens":3,"decode_duration_ms":60.0});
    let row = state
        .event(done.to_string().as_bytes(), 67., c)
        .unwrap()
        .unwrap();
    assert_eq!(row.ttft, 7.);
    assert_eq!(row.ok, Some(true));
    assert_eq!(row.hash, sha256(" **90**"));
    assert!(!json!(row).to_string().contains("**90**"));
}

#[tokio::test]
async fn loopback_ndjson_handles_fragmentation_and_requires_completion() {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    let server = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let daemon = format!("http://{}", server.local_addr().unwrap());
    let child = tokio::spawn(async move {
        for done in [true, false] {
            let (mut socket, _) = server.accept().await.unwrap();
            let mut request = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                let n = socket.read(&mut chunk).await.unwrap();
                assert!(n > 0);
                request.extend_from_slice(&chunk[..n]);
                let Some(i) = request.windows(4).position(|w| w == b"\r\n\r\n") else {
                    continue;
                };
                let Ok(body) = serde_json::from_slice::<Value>(&request[i + 4..]) else {
                    continue;
                };
                assert!(request.starts_with(b"POST /chat/stream HTTP/1.1\r\n"));
                assert_eq!(body["model_id"], "strata::model.gguf");
                assert_eq!(
                    body["options"],
                    json!({"temperature":0,"thinking":false,"max_tokens":32})
                );
                break;
            }
            socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nConnection: close\r\n\r\n").await.unwrap();
            let line = json!({"event":"answer_delta","delta":"CIDADÃOS"}).to_string();
            let split = line.find('Ã').unwrap() + 1;
            socket.write_all(&line.as_bytes()[..split]).await.unwrap();
            socket.write_all(&line.as_bytes()[split..]).await.unwrap();
            socket.write_all(b"\r\n").await.unwrap();
            if done {
                let event = json!({"event":"done","generation_tps":50.,"prompt_tokens":40,"cached_prompt_tokens":0,"completion_tokens":3,"decode_duration_ms":60.0});
                socket
                    .write_all(event.to_string().as_bytes())
                    .await
                    .unwrap();
            }
        }
    });
    let client = Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let c = &cases(Suite::Probe)[20];
    assert!(measure(&client, "http://example.com", "model.gguf", c)
        .await
        .is_err());
    let row = measure(&client, &daemon, "model.gguf", c).await.unwrap();
    assert_eq!(row.ok, Some(true));
    assert_eq!(row.hash, sha256("CIDADÃOS"));
    assert!(measure(&client, &daemon, "strata::model.gguf", c)
        .await
        .is_err());
    child.await.unwrap();
}
