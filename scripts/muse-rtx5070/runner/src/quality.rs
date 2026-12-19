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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_case_accepts_a_correct_completion_and_rejects_a_near_miss() {
        let pairs = [
            ("rust", "xs . get( i ).copied( )", "xs.get(i).cloned()"),
            ("python", "[3, 4, 5]", "[1,3,5]"),
            (
                "consulta",
                r#"{"arguments":{"historico":false,"id":418},"name":"consultar_pedido"}"#,
                r#"{"name":"cancelar_pedido","arguments":{"id":418}}"#,
            ),
            (
                "reserva",
                r#"{"name":"reservar","arguments":{"unidades":4,"lote":"C9"}}"#,
                r#"{"name":"reservar","arguments":{"unidades":6,"lote":"C9"}}"#,
            ),
            ("caixas", "43", "44"),
            ("ordem", "DBEAC", "DBECA"),
            (
                "registros",
                r#"{"total":99,"ids":["P08","P02","P06"]}"#,
                r#"{"total":99,"ids":["P08","P06","P02"]}"#,
            ),
            ("recuperacao", "M9472", "M9742"),
            ("portugues", "faz  havia existem", "faz haviam existem"),
        ];
        let tasks = cases();
        assert_eq!(tasks.len(), pairs.len());
        for ((id, prompt, cap), (key, good, bad)) in tasks.iter().zip(pairs) {
            assert_eq!(*id, key);
            assert!(!prompt.is_empty() && (320..=768).contains(cap));
            assert!(score(id, good), "{id}");
            assert!(!score(id, bad), "{id}");
            assert!(!score(id, ""), "{id}");
        }
    }

    #[test]
    fn rejects_extra_content_or_duplicated_json_fields() {
        assert!(!score(
            "consulta",
            r#"{"name":"consultar_pedido","arguments":{"id":0,"id":418,"historico":false}}"#
        ));
        assert!(!score("python", "Resultado [3, 4, 5]"));
        assert!(!score("rust", "xs.get(i).copied(); panic!()"));
        assert!(!score("rust", "xs.ge t(i).copied()"));
        assert!(!score("caixas", "43 kits"));
        assert!(!score("other", "43"));
    }
}
