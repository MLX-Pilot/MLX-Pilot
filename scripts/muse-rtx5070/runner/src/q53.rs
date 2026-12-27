//! Original Qwen4 weight-selection battery. The sender only receives Jobs.
use super::Job;
use anyhow::{ensure, Result};
use serde::{
    de::{Error, MapAccess, SeqAccess, Visitor},
    Deserialize, Deserializer,
};
use serde_json::Value;
use std::{collections::HashSet, fmt, sync::LazyLock};
use unicode_normalization::UnicodeNormalization;

const PROMPTS: &str = include_str!("../../mac/q53/prompts.json");
const ANSWERS: &str = include_str!("../../mac/q53/gabarito.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    category: String,
    key: Value,
    prompt: String,
    max_tokens: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Solution {
    category: String,
    key: String,
    expected: String,
}

static KEY: LazyLock<Vec<Solution>> =
    LazyLock::new(|| serde_json::from_str(ANSWERS).expect("embedded q53 answer key"));

pub fn plan() -> Result<Vec<Job>> {
    let requests: Vec<Request> = serde_json::from_str(PROMPTS)?;
    ensure!(requests.len() == 53 && KEY.len() == 36, "incomplete q53");
    let mut ids = HashSet::new();
    let mut jobs = Vec::with_capacity(53);
    for (i, r) in requests.into_iter().enumerate() {
        let (category, number, limit) = match i {
            0 => ("warmup", Some(0), 64),
            1..=3 => ("repeat", Some(i - 1), 64),
            4..=13 => (
                if i % 2 == 0 { "short" } else { "long" },
                Some((i - 4) / 2),
                128,
            ),
            14..=37 => ("quality", None, 512),
            38..=49 => ("routine", None, 128),
            _ => ("open", None, 256),
        };
        ensure!(
            r.category == category && r.max_tokens == limit,
            "q53 order or limit at {i}"
        );
        let key = if let Some(n) = number {
            ensure!(r.key.as_u64() == Some(n as u64), "q53 numeric key at {i}");
            n.to_string()
        } else {
            r.key
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| anyhow::anyhow!("q53 key at {i}"))?
                .to_owned()
        };
        let id = format!("{category}-{key}");
        ensure!(
            !r.prompt.is_empty() && ids.insert(id.clone()),
            "empty or repeated q53 case"
        );
        if (14..50).contains(&i) {
            let solution = &KEY[i - 14];
            ensure!(
                solution.category == category
                    && solution.key == key
                    && !solution.expected.is_empty(),
                "q53 answer key at {i}"
            );
        }
        jobs.push((id, r.prompt, limit));
    }
    ensure!(
        jobs[1..4].iter().all(|job| job.1 == jobs[0].1),
        "changed repeat prompt"
    );
    Ok(jobs)
}

pub fn score(id: &str, answer: &str) -> Option<bool> {
    let (category, key) = id.split_once('-')?;
    let expected = &KEY
        .iter()
        .find(|s| s.category == category && s.key == key)?
        .expected;
    Some(if category == "routine" {
        routine(answer, expected)
    } else {
        quality(answer, expected)
    })
}

fn unwrap_pair<'a>(s: &'a str, tag: &str) -> Option<&'a str> {
    s.strip_prefix(tag)?.strip_suffix(tag).map(str::trim)
}

fn unbold(s: &str) -> Option<&str> {
    unwrap_pair(s, "**").or_else(|| unwrap_pair(s, "__"))
}

fn routine(answer: &str, expected: &str) -> bool {
    let s = answer.trim();
    let bare = if let Some(body) = s.strip_suffix('.') {
        let body = body.trim();
        unbold(body).unwrap_or(body)
    } else {
        let body = unbold(s).unwrap_or(s);
        body.strip_suffix('.').unwrap_or(body).trim()
    };
    bare.eq_ignore_ascii_case(expected)
}

fn unmark(s: &str) -> &str {
    let s = s.trim();
    if let Some(block) = s.strip_prefix("```").and_then(|b| b.strip_suffix("```")) {
        if let Some((lang, body)) = block.split_once('\n') {
            if matches!(
                lang.trim().to_ascii_lowercase().as_str(),
                "" | "json" | "txt" | "text" | "plaintext" | "markdown" | "md"
            ) {
                return body.trim();
            }
        }
        return block.trim();
    }
    unbold(s)
        .or_else(|| unwrap_pair(s, "`"))
        .or_else(|| unwrap_pair(s, "*"))
        .unwrap_or(s)
}

fn normalize(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        .nfc()
        .collect()
}

fn quality(answer: &str, expected: &str) -> bool {
    let body = unmark(answer);
    if expected.starts_with(['{', '[']) {
        let Ok(value) = serde_json::from_str::<StrictJson>(body) else {
            return false;
        };
        return serde_json::from_str::<StrictJson>(expected).is_ok_and(|k| k.0 == value.0);
    }
    // Keep word boundaries (por que / porque) and digits intact.
    let normalized = |s: &str| {
        let mut value = normalize(s);
        for sep in ['|', ',', ':', '/'] {
            value = value
                .split(sep)
                .map(str::trim)
                .collect::<Vec<_>>()
                .join(&sep.to_string());
        }
        value
    };
    normalized(body) == normalized(expected)
}

// Only integer, string, list and object values occur in this key. Reject
// duplicate fields before serde_json::Value could silently keep the last one.
struct StrictJson(Value);
impl<'de> Deserialize<'de> for StrictJson {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(StrictVisitor)
    }
}
struct StrictVisitor;
impl<'de> Visitor<'de> for StrictVisitor {
    type Value = StrictJson;
    fn expecting(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt.write_str("integer, string, array or object")
    }
    fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
        Ok(StrictJson(v.into()))
    }
    fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
        Ok(StrictJson(v.into()))
    }
    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
        Ok(StrictJson(normalize(v).into()))
    }
    fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> Result<Self::Value, S::Error> {
        let mut values = Vec::new();
        while let Some(StrictJson(v)) = seq.next_element()? {
            values.push(v);
        }
        Ok(StrictJson(Value::Array(values)))
    }
    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
        let mut fields = serde_json::Map::new();
        while let Some((k, StrictJson(v))) = map.next_entry::<String, StrictJson>()? {
            if fields.insert(normalize(&k), v).is_some() {
                return Err(M::Error::custom("duplicate normalized JSON key"));
            }
        }
        Ok(StrictJson(Value::Object(fields)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_only_extends_the_53_limits() -> Result<()> {
        let original = crate::plan("q53")?;
        let extended = crate::plan("q53-room")?;
        let wide = crate::plan("q53-wide")?;
        assert_eq!((extended.len(), wide.len()), (53, 53));
        for ((a, b), c) in original.iter().zip(&extended).zip(&wide) {
            assert_eq!((&a.0, &a.1), (&c.0, &c.1));
            assert_eq!(crate::grade(a, ""), crate::grade(c, ""));
            assert_eq!(c.2, if a.0.starts_with("long-") { 1200 } else { 3072 });
            assert_eq!((&a.0, &a.1), (&b.0, &b.1));
            assert_eq!(crate::grade(a, ""), crate::grade(b, ""));
            assert!(a.2 < b.2);
            assert_eq!(b.2, 1024);
        }
        Ok(())
    }

    #[test]
    fn embedded_plan_and_key() -> Result<()> {
        // Protect this exact fixture, independent of the checkout's line endings.
        let digest = |s: &str| crate::hash(s.trim().replace("\r\n", "\n").as_bytes());
        assert_eq!(
            digest(PROMPTS),
            "c965bd2ee2fc9786b9e2e6fcb8244de738a6a2230418192c188c813382b98813"
        );
        assert_eq!(
            digest(ANSWERS),
            "81c2a8082561c3cb8ae70bc7d95757ece20a28331b3a52c9d0a0ddbde38b22b3"
        );
        let jobs = plan()?;
        assert_eq!(jobs.len(), 53);
        assert_eq!(
            jobs.iter().filter(|j| score(&j.0, "").is_some()).count(),
            36
        );
        assert_eq!(jobs[52].0, "open-incerteza");
        for s in KEY.iter() {
            let id = format!("{}-{}", s.category, s.key);
            assert_eq!(score(&id, &s.expected), Some(true), "{id}");
            assert_eq!(
                score(&id, &format!("Resposta: {}", s.expected)),
                Some(false),
                "{id}"
            );
        }
        Ok(())
    }

    #[test]
    fn routine_only_accepts_a_letter() {
        for s in ["b", " **B**. ", "b.", "__b.__", "**b.**"] {
            assert!(routine(s, "B"), "{s}");
        }
        for s in [
            "B)",
            "(B)",
            "B..",
            "**B.**.",
            "`B`",
            "B: sim",
            "**B** ou A",
            "**B",
            "D",
        ] {
            assert!(!routine(s, "B"), "{s}");
        }
    }

    #[test]
    fn unicode_and_markdown_preserve_meaning() {
        assert!(quality("**A\u{300} | a | ÀS | A**", "à|a|às|a"));
        assert!(quality(
            "`Por  que | porque | porquê | por quê`",
            "por que|porque|porquê|por quê"
        ));
        assert!(!quality(
            "porque|por que|porquê|por quê",
            "por que|porque|porquê|por quê"
        ));
        assert!(!quality("25 000", "25000"));
        assert!(!quality("25000.", "25000"));
        assert!(!quality("```14000\n25000\n```", "25000"));
    }

    #[test]
    fn format_allows_object_order_and_rejects_ambiguous_or_wrong_types() {
        let expected = r#"{"itens":["B","D","E"],"pontos":17}"#;
        assert!(quality(
            "```json\n{\"pontos\":17,\"itens\":[\"B\",\"D\",\"E\"]}\n```",
            expected
        ));
        for s in [
            r#"{"itens":["B","D","E"],"pontos":4,"pontos":17}"#,
            r#"{"itens":["B","D","E"],"PONTOS":4,"pontos":17}"#,
            r#"{"itens":["B","D","E"],"pontos":17.0}"#,
            r#"{"itens":["B","D","E"],"pontos":"17"}"#,
            r#"{"itens":["B","E","D"],"pontos":17}"#,
        ] {
            assert!(!quality(s, expected), "{s}");
        }
        assert!(serde_json::from_str::<StrictJson>(r#"[{"a":1,"\u0061":2}]"#).is_err());
    }
}
