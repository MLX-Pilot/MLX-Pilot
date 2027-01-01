# Task to run on this Mac mini and document on GitHub

> **English reading edition.** Use the [original Portuguese protocol](PROMPT-MAC-MINI.md) as the source for reproduction. The Rust excerpts, including the test prompts, field names and answer checks, are reproduced verbatim.

In MLX-Pilot/MLX-Pilot, investigate, implement useful adjustments and test Muse Glimmer 1.5 30B against Qwen4-35B-A3B on this Mac mini. I expect an M4 with 24 GiB of unified memory. Confirm the actual hardware. I want to know which configuration to use on the Mac for chat, coding and tools, and which Muse quantizations merit later testing on the 12 GB RTX 5070. Continue until you have completed the measurements, documented the limitations and published the results on GitHub. Reply in Portuguese.

## Preparation

1. Follow AGENTS.md. Inspect Git status, remotes and working branches. Confirm the repository, fetch and start from the updated remote main branch. Preserve local changes and profiles. Use a separate worktree if work is pending. Create the branch `test/muse-qwen4-mac-m4-<aaaammdd>` using the actual date. Never discard other people's work or force-push.
2. Read `docs/mlx-thinking.md`, `docs/benchmarks/mlx-m4-2026-12-19/README.md`, `crates/engine-builder/src/bench.rs` and the MLX and llama.cpp providers. Look for newer tests. The historical Mac result of 32.78 tokens/s comes from a different suite. Repeat the measurement with this task's prompts.
3. Record the chip, GPU cores, macOS, physical and available memory, memory pressure, swap, disk space, versions and installed models. Preserve the default model, Chat and Agent state and personal files. Use only local endpoints and free ports. Keep the server off the network.
4. Prioritize existing resources. Write new collection and validation code in Rust without introducing Node.js or any other runtime requirement for the app. You may measure existing external inference runtimes separately. Leave the UI unchanged. If an adjustment requires reusable code, keep it optional and cover it with tests.

## Models and optimization

- Start with the best Qwen4-35B-A3B already installed on the Mac. Identify the actual quantization, engine, template, PLE table handling, context, KV and reasoning settings. Test the usual configuration and `low` where supported. Include reasoning off when available. Check MLX, MLX-LM, oMLX, MTP and DFlash2 only where compatibility can be demonstrated. Distinguish a model with pruned experts from the original.
- Use the [Unsloth GGUF](https://huggingface.co/unsloth/Muse-Glimmer-1.5-30B-GGUF) and the [Muse guide](https://unsloth.ai/docs/models/muse-glimmer). Start with `Muse-Glimmer-1.5-30B-UD-Q4_K_XL.gguf`, revision `2f2d818a542e31d00203291df69713c8fbbf11bf`, SHA-256 `638bff03d01a73b9a6efb869f8044e629f42664e947d1fc41956cdc192d584fa`. Reuse intact downloads. Verify size and hash. Use native arm64 llama.cpp with Metal, the official template, text and `low` reasoning. Windows used b13514. Record the commit used on the Mac.
- Measure Muse without a helper first and then with `dflash-Muse-Glimmer-1.5-30B-Q4_K_M.gguf` from the same revision, SHA-256 `06617fd223cfaaa9ced6eb06d926a63e28b91f3ddfe9601de39933203f0e4be9`, if the backend supports it and there is enough headroom. Check the logs to confirm that DFlash2 is active and proposals are being accepted. Try windows of 4, 7 and up to 15 with a threshold of 0.4. Do not carry over the Windows split of 31 layers to the Mac. Test the layer distribution suitable for Metal, batch size, threads and loading mode, varying one setting at a time where possible. Use the short screening run to eliminate poor configurations.
- Search the weight repository's current inventory for smaller versions in the same family. If available and compatible, test one option around 3 bits and another around 2 bits or IQ. Prioritize a variant that could leave headroom for KV, buffers and workspace on a 12 GB GPU. Record actual byte counts, provenance and any weight differences. Gather quality evidence before recommending compression. Consider native MLX for Muse if a validated implementation exists. Do not invent variants.
- Investigate the feasibility of converting dense Muse to MoE. Distinguish quantization, pruning, tensor splitting and learned sparse routing. Cite primary sources. If no reliable conversion exists with a validated router and weights, document training requirements and cost. Do not train a new 30B model for this task. Prioritize what you can measure with the available weights.
- Run one workload at a time. Check disk space before downloading, preserve existing models, avoid sustained swapping and stop the variant if pressure becomes critical or the system risks freezing. Record failures and retain the other measurements. Unified memory and dedicated VRAM behave differently. The Mac can shortlist candidates for the 5070, but only tests on the card itself can confirm full residency and speed.

## Reproducible protocol

If the kit accompanies the message, read `suite.json` at its root. It contains the exact texts, order and limits. Use only `prompt` as the user message. Keep answer keys away from the model. The `windows-*.jsonl` series are external RTX 5070 references and must stay out of the Mac statistics. The times in `ttft`, `visible_ms` and `total_ms` are in milliseconds. If you received only this file, use the appendix to reconstruct the same suite from Pilot commit `bb6b487f89cffbb354cc9cd4c185004fef74f0e1` without rolling back the current branch.

1. Use a 4,096-token context, one sequence, temperature zero, seed 42 where supported, a fresh conversation per request and streaming. Disable prompt caching when possible. Record reused tokens, the parameters actually applied and tokenizer differences. Confirm the reasoning level in the template or response. Keep results separate by mode.
2. Use `probe` for screening. For the finalists, run `main` with one excluded warm-up and 24 measured requests. These include five short/long pairs with a 128-token limit, code and Portuguese text with a 512-token limit, three JSON lists of ten products and nine verifiable questions. Compare SHA-256 hashes of the exact UTF-8 text and the limits for each ID. Switch the finalists' order in a second independent round after reloading. Record any case where the limit is reached before visible text appears. Run extra tests with larger output budgets in a separate series and retain the original attempt.
3. For each request, record the model and revision, engine and version, options, ID, prompt hash, limit, input and output tokens, cache, prefill, decode, time to first chunk, time to first visible answer, total time, end-to-end tokens/s, termination, correctness and draft acceptance. Use the native counter or the correct tokenizer. Use null for any missing metric and explain why. Keep internal reasoning private. Record startup, resident memory, backend peak where available, free unified memory, pressure, swap delta and stability. RSS and Metal allocations can overlap. Do not sum them as independent memory pools.
4. Report medians by scenario and round, dispersion, total visible responses, errors and strict scores. Review content separately when an answer includes extra text. Never execute generated code or suggested calls. Speed samples cannot establish program correctness. When comparing settings for the same model, recommend a future automatic switch only if both rounds confirm a combined gain of at least 5% across short and long inputs, at most 3% regression per group, at most 10% increases in TTFT and latency, and no loss of correct or visible answers. Do not apply any change automatically.

## Delivery on GitHub

- Create `docs/benchmarks/muse-qwen4-mac-m4-<aaaammdd>/` with `README.md`, `resultados.jsonl` and `resumo.json`. Include date and time zone, hardware, commits, sources, commands, reproducible configurations, tables, memory, quality, gains, failures, limitations and recommendations by use case. Clearly separate Mac measurements, Windows references and estimates for the 5070. Identify which tests completed, failed or were skipped and why.
- On Windows, Muse Q4 with DFlash2 delivered 8.05 tokens/s on short inputs and 6.36 on long inputs, scoring 9/9 under strict grading. Qwen4 GSQ-RCO Q3_K in Strata with MTP 3 and reasoning off delivered 119.8 and 121.9 respectively, with a strict score of 2/9. In `low`, Qwen4 scored 4/9 under strict grading and 8/9 for content. Use these numbers only as context. The goal is to identify the best local configuration using evidence from this machine.
- Validate the files, counts and hashes. If Rust code changed, run fmt, clippy and the relevant tests. Review the diff and commit only the material for this task. Exclude weights, binaries, caches, personal data, credentials and private paths. Push the branch to the confirmed repository and open a draft PR targeting `main` with links to the report and results. Confirm the remote SHA and verify that the files are accessible. Do not merge, publish a release, push directly to main, delete branches or write to SQL. If publication authorization is missing, preserve the local branch and commit, deliver a results package and describe the exact blocker.
- When finished, reply with the PR link, branch, commit, report, winner by scenario, resource consumption, scores, effect of quantization and next tests for the RTX 5070. Never attribute simulated results to hardware.

## Appendix for reproduction without the ZIP archive

The following excerpts are reference material from the Windows trial. Use them to generate the prompts and check the answers. In the first excerpt, `cases` and `Suite` come from `mlx_engine_builder::bench` at the revision above. If necessary, retrieve the file with `git show bb6b487f89cffbb354cc9cd4c185004fef74f0e1:crates/engine-builder/src/bench.rs`. The second excerpt contains `quality::cases` and `quality::score`. Use only the `probe` and `main` series. A strict pass also requires normal termination (`stop`) without truncation. The product lists use `valid_list(resposta, 10)`.

### Building cases and validating lists

```rust
use anyhow::{bail, Result};
use mlx_engine_builder::bench::{cases, Suite};
use serde_json::Value;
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
```

### The quality module

```rust
use serde_json::{json, Value};
use std::fmt::Write;

pub fn cases() -> Vec<(&'static str, String, u32)> {
    let mut log = String::from("O arquivo contém revisões fora de ordem.\n");
    for n in 300..365 {
        writeln!(
            log,
            "Protocolo {n}, revisão 1, lacre K{:04}.",
            (n * 467 + 11) % 10000
        )
        .unwrap();
        if n == 322 {
            log.push_str("Protocolo 317, revisão 3, lacre M9472.\n");
        }
        if n == 348 {
            log.push_str("Protocolo 317, revisão 2, lacre M9742.\n");
        }
    }
    log.push_str("Qual é o lacre da revisão de maior número do protocolo 317? Responda apenas com o código exato do lacre.");
    vec![
        ("rust", "Complete o corpo de fn ler(xs: &[i32], i: usize) -> Option<i32> em Rust. Retorne uma cópia do elemento no índice i ou None se ele não existir. Comece por xs, chame get com i e encadeie copied. Devolva só essa expressão em uma linha, sem parênteses extras, ponto e vírgula ou Markdown.".into(), 384),
        ("python", "Em Python 3, o que o programa imprime? Responda somente com a lista em JSON, sem Markdown.\nfs = [lambda x: x + i for i in range(3)]\nprint([f(k) for k, f in enumerate(fs, 1)])".into(), 512),
        ("consulta", "Simule uma única chamada de ferramenta. As opções são consultar_pedido(id, historico) e cancelar_pedido(id). O cliente diz “Não cancele o pedido 418. Só quero saber o status atual, sem histórico”. Responda apenas com o objeto JSON contendo name e arguments. Use o nome exato da função e um objeto com os parâmetros nomeados. id é inteiro e historico é booleano.".into(), 384),
        ("reserva", "Uma busca retornou lotes com id, unidades livres e preço unitário em reais. A7 tem 2 a R$ 9, B8 tem 4 a R$ 13, C9 tem 6 a R$ 11 e D2 tem 8 a R$ 15. Simule a reserva de 4 unidades no lote mais barato capaz de atender sozinho. Retorne somente um objeto JSON com name igual a reservar e arguments contendo apenas lote (id em texto) e unidades (inteiro solicitado).".into(), 512),
        ("caixas", "Recebi 18 caixas com 24 peças cada. Descartei 37 peças e separei as demais em kits de 9. Quantos kits completos montei? Responda somente com o número inteiro em algarismos.".into(), 512),
        ("ordem", "Execute uma vez cada tarefa A, B, C, D e E, em sequência. A fica imediatamente antes de C. B fica imediatamente antes de E. D vem antes de B e E vem antes de C. Retorne a única sequência possível com cinco letras maiúsculas sem separadores.".into(), 640),
        ("registros", "Os registros são P06 ativo 28, P11 cancelado 28, P08 ativo 43, P02 ativo 28, P05 ativo 9. Selecione apenas os ativos com valor de pelo menos 28. Ordene por valor decrescente, com desempate por ID crescente. Responda apenas com o objeto JSON com duas chaves, ids (lista ordenada dos IDs selecionados) e total (soma inteira dos valores selecionados).".into(), 512),
        ("recuperacao", log, 512),
        ("portugues", "Complete as lacunas segundo a norma-padrão. “___ três anos que saí. Naquela época ___ poucas lojas. Agora ___ várias.” Escolha, na ordem, entre faz/fazem, havia/haviam e existe/existem. Responda só com as três formas verbais em minúsculas, separadas por espaços.".into(), 384),
    ]
}

fn exact_json(answer: &str, expected: Value) -> bool {
    // None of the target strings contain a colon. Count fields before duplicate keys collapse.
    answer.matches(':').count() == expected.to_string().matches(':').count()
        && serde_json::from_str::<Value>(answer).is_ok_and(|actual| actual == expected)
}

pub fn score(id: &str, answer: &str) -> bool {
    let answer = answer.trim();
    match id {
        "rust" => {
            let mut line = answer;
            for token in ["xs", ".", "get", "(", "i", ")", ".", "copied", "(", ")"] {
                let Some(rest) = line.trim_start_matches([' ', '\t']).strip_prefix(token) else {
                    return false;
                };
                line = rest;
            }
            line.is_empty()
        }
        "python" => exact_json(answer, json!([3, 4, 5])),
        "consulta" => exact_json(
            answer,
            json!({"name":"consultar_pedido","arguments":{"id":418,"historico":false}}),
        ),
        "reserva" => exact_json(
            answer,
            json!({"name":"reservar","arguments":{"lote":"C9","unidades":4}}),
        ),
        "caixas" => answer.bytes().all(|b| b.is_ascii_digit()) && answer.parse::<u32>() == Ok(43),
        "ordem" => answer == "DBEAC",
        "registros" => exact_json(answer, json!({"ids":["P08","P02","P06"],"total":99})),
        "recuperacao" => answer == "M9472",
        "portugues" => answer
            .split_ascii_whitespace()
            .eq(["faz", "havia", "existem"]),
        _ => false,
    }
}
```
