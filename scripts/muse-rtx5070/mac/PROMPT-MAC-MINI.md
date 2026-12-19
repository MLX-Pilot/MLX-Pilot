# Tarefa para executar neste Mac mini e registrar no GitHub

No repositório MLX-Pilot/MLX-Pilot, investigue, implemente os ajustes úteis e execute testes físicos do Muse Glimmer 1.5 30B contra o Qwen4-35B-A3B neste Mac mini. Espero um M4 com 24 GiB de memória unificada. Confirme o hardware real. Quero saber qual configuração usar no Mac para conversa, código e ferramentas, e quais quantizações do Muse valem um teste posterior na RTX 5070 de 12 GB. Trabalhe até concluir as medições, documentar as limitações e publicar os resultados no GitHub. Responda em português.

## Preparação

1. Siga AGENTS.md. Inspecione o estado do Git, os remotos e as branches de trabalho. Confirme o repositório correto, faça fetch e parta da main remota atualizada. Preserve alterações locais e perfis. Se houver trabalho pendente, use uma worktree separada. Crie a branch `test/muse-qwen4-mac-m4-<aaaammdd>` com a data real. Não descarte trabalho alheio nem use push forçado.
2. Leia `docs/mlx-thinking.md`, `docs/benchmarks/mlx-m4-2026-12-19/README.md`, `crates/engine-builder/src/bench.rs` e os provedores MLX e llama.cpp. Procure testes mais recentes. Os 32,78 tokens/s históricos do Mac vêm de outra bateria. Repita a medição com os prompts desta tarefa.
3. Inventarie chip, núcleos de GPU, macOS, memória física e disponível, pressão de memória, swap, espaço de disco, versões e modelos instalados. Preserve o modelo padrão, o estado do Chat e do Agente e os arquivos pessoais. Use somente endpoints locais e portas livres. Não exponha o servidor à rede.
4. Priorize o que já existe. Faça o novo código de coleta e validação em Rust, sem introduzir Node.js ou outro requisito de runtime no aplicativo. Runtimes externos de inferência já disponíveis podem ser medidos separadamente. Não faça mudanças na interface. Caso o ajuste exija código reutilizável, mantenha-o opcional e cubra-o com testes.

## Modelos e otimização

- Comece pelo melhor Qwen4-35B-A3B já instalado no Mac. Identifique a quantização, o motor, o template, o tratamento das tabelas PLE, o contexto, o KV e o raciocínio efetivamente usados. Teste a configuração habitual e `low` quando suportado. Inclua o modo sem raciocínio quando disponível. Verifique MLX, MLX-LM, oMLX, MTP e DFlash2 apenas onde houver compatibilidade demonstrável. Não confunda um modelo com poda de especialistas com o original.
- Use o [GGUF da Unsloth](https://huggingface.co/unsloth/Muse-Glimmer-1.5-30B-GGUF) e o [guia do Muse](https://unsloth.ai/docs/models/muse-glimmer). Comece pelo arquivo `Muse-Glimmer-1.5-30B-UD-Q4_K_XL.gguf`, revisão `2f2d818a542e31d00203291df69713c8fbbf11bf`, SHA-256 `638bff03d01a73b9a6efb869f8044e629f42664e947d1fc41956cdc192d584fa`. Reaproveite downloads íntegros. Valide tamanho e hash. Use llama.cpp nativo arm64 com Metal, template oficial, texto e raciocínio `low`. O Windows usou b13514. Registre o commit usado no Mac.
- Meça o Muse sem auxiliar e depois com `dflash-Muse-Glimmer-1.5-30B-Q4_K_M.gguf` da mesma revisão, SHA-256 `06617fd223cfaaa9ced6eb06d926a63e28b91f3ddfe9601de39933203f0e4be9`, se o backend suportar e houver folga. Verifique nos logs se o DFlash2 está ativo e há propostas aceitas. Experimente janelas de 4, 7 e até 15 com limiar 0,4. Não transplante a divisão de 31 camadas do Windows para o Mac. Teste a distribuição adequada ao Metal, tamanho dos lotes, threads e modo de carga, uma variável por vez quando possível. Use a triagem curta para eliminar configurações ruins.
- Pesquise no inventário atual do repositório de pesos as versões menores da mesma família. Se disponíveis e compatíveis, teste uma opção de aproximadamente 3 bits e uma de aproximadamente 2 bits ou IQ, priorizando uma que possa deixar folga para KV, buffers e área de trabalho em uma GPU de 12 GB. Registre bytes reais, procedência e eventuais diferenças de pesos. Reúna evidência de qualidade antes de recomendar compressão. Considere também MLX nativo do Muse se existir implementação validada. Não invente variantes.
- Investigue a viabilidade de converter o Muse denso em MoE. Distinga quantização, poda, divisão de tensores e roteamento esparso aprendido. Cite fontes primárias. Se não existir conversão confiável com roteador e pesos validados, documente os requisitos de treinamento e o custo. Não treine um novo 30B nesta tarefa. Priorize o que puder medir com os pesos disponíveis.
- Faça uma carga por vez. Verifique o espaço antes dos downloads, não apague modelos existentes, evite swap sustentado e pare a variante se houver pressão crítica ou risco de travamento. Registre falhas e preserve as demais medições. Memória unificada e VRAM dedicada têm comportamentos diferentes. O Mac pode selecionar candidatos para a 5070, mas só o teste na própria placa confirma residência completa e velocidade.

## Protocolo reproduzível

Se o kit acompanhar a mensagem, leia `suite.json` na raiz. Ele contém os textos exatos, ordem e limites. Use somente `prompt` como mensagem do usuário. Não envie gabaritos ao modelo. As séries `windows-*.jsonl` são referências externas da RTX 5070 e não devem entrar nas estatísticas do Mac. Os tempos em `ttft`, `visible_ms` e `total_ms` estão em milissegundos. Se recebeu apenas este arquivo, use o apêndice para reconstruir a mesma bateria a partir do commit `bb6b487f89cffbb354cc9cd4c185004fef74f0e1` do Pilot, sem retroceder a branch atual.

1. Use 4.096 tokens de contexto, uma sequência, temperatura zero, seed 42 quando suportada, conversa nova por pedido, streaming e cache de prompt desligado quando possível. Registre os tokens reutilizados, os parâmetros realmente aplicados e diferenças de tokenizador. Confirme o nível de raciocínio no template ou na resposta. Mantenha separados os resultados por modo.
2. Use `probe` para triagem. Nos finalistas execute `main` com um aquecimento excluído e 24 pedidos medidos. São cinco pares curtos/longos de 128 tokens, código e texto em português de 512 tokens, três listas JSON de dez produtos e nove questões verificáveis. Compare os SHA-256 do texto UTF-8 exato e os limites por ID. Alterne a ordem dos finalistas em uma segunda rodada independente após recarga. Se o limite acabar antes do texto visível, registre o caso. Faça testes extras com mais saída em outra série, sem substituir a tentativa original.
3. Registre por pedido o modelo e revisão, motor e versão, opções, ID, hash do prompt, limite, tokens de entrada e saída, cache, prefill, decode, tempo até o primeiro trecho, tempo até a primeira resposta visível, tempo total, tokens/s de ponta a ponta, término, acerto e aceitação de drafting. Use contador nativo ou tokenizador correto. Quando faltar uma métrica, use nulo e explique. Não publique raciocínio interno. Registre partida, memória residente, pico do backend quando disponível, memória unificada livre, pressão, delta de swap e estabilidade. Não some RSS e alocações Metal como se fossem memórias independentes.
4. Apresente medianas por cenário e rodada, dispersão, total de respostas visíveis, erros e acertos estritos. Revise o conteúdo separadamente quando a resposta traz texto extra. Não execute código gerado nem chamadas sugeridas. Os recortes de velocidade não provam correção de programas. Quando a comparação for entre ajustes do mesmo modelo, só recomende troca automática futura com ganho combinado de pelo menos 5% em curto e longo, regressão por grupo de até 3%, aumento de TTFT e latência de até 10%, sem perda de acertos ou de respostas visíveis, confirmado nas duas rodadas. Não aplique automaticamente nenhuma mudança.

## Entrega no GitHub

- Crie `docs/benchmarks/muse-qwen4-mac-m4-<aaaammdd>/` com `README.md`, `resultados.jsonl` e `resumo.json`. Inclua data e fuso, hardware, commits, fontes, comandos, configurações reproduzíveis, tabelas, memória, qualidade, ganhos, falhas, limitações e recomendação por uso. Separe explicitamente resultados medidos no Mac, referências do Windows e estimativas para a 5070. Identifique quais testes terminaram, falharam ou foram pulados e por quê.
- No Windows, o Muse Q4 com DFlash2 fez 8,05 tokens/s nas entradas curtas e 6,36 nas longas, com 9/9 acertos estritos. O Qwen4 GSQ-RCO Q3_K no Strata MTP 3 sem raciocínio fez 119,8 e 121,9, com 2/9 estritos. Em `low`, o Qwen4 acertou 4/9 estritos e 8/9 por conteúdo. Use esses dados apenas como contexto. O alvo é encontrar a melhor configuração local com evidência própria.
- Valide os arquivos, contagens e hashes e, se houver alterações Rust, rode fmt, clippy e testes relevantes. Revise o diff e inclua no commit só o material da tarefa. Exclua pesos, binários, caches, dados pessoais, credenciais e caminhos privados. Faça push da branch para o repositório confirmado e abra um PR em rascunho para `main` com links para o relatório e os resultados. Confirme o SHA remoto e que os arquivos estão acessíveis. Não faça merge, release, push direto na main, exclusão de branches nem gravação em SQL. Se faltar autorização de publicação, preserve a branch e o commit local, entregue um pacote dos resultados e explique o bloqueio exato.
- Ao terminar, responda com o link do PR, branch, commit, relatório, vencedor por cenário, consumo, acertos, efeito da quantização e próximos testes para a RTX 5070. Não atribua resultados simulados ao hardware.

## Apêndice para reprodução sem o ZIP

Os trechos a seguir são material de referência do ensaio do Windows. Use-os para gerar os prompts e conferir as respostas. No primeiro trecho, `cases` e `Suite` são de `mlx_engine_builder::bench` na revisão indicada acima. Se precisar, recupere o arquivo com `git show bb6b487f89cffbb354cc9cd4c185004fef74f0e1:crates/engine-builder/src/bench.rs`. As funções `quality::cases` e `quality::score` estão no segundo trecho. Use apenas as séries `probe` e `main`. A aprovação estrita exige também término normal (`stop`), sem truncamento. As listas de produtos usam `valid_list(resposta, 10)`.

### Construção dos casos e validação de listas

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

### Módulo quality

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
