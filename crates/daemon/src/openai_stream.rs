use std::time::Instant;

use mlx_ollama_core::ProviderError;
use serde_json::Value;
use tokio::sync::mpsc;

use crate::{chat_stream::ChatStreamEvent, OllamaThinkingParser};

const MAX_BYTES: usize = 1024 * 1024;

fn unavailable(details: impl Into<String>) -> ProviderError {
    ProviderError::Unavailable {
        details: details.into(),
    }
}

pub(super) async fn forward(
    incoming: &mut reqwest::Response,
    tx: &mpsc::Sender<ChatStreamEvent>,
    started: Instant,
    parse_think_tags: bool,
) -> Result<(), ProviderError> {
    let mut line = Vec::new();
    let mut data = Vec::new();
    let mut tags = parse_think_tags.then(OllamaThinkingParser::default);
    let mut done = ChatStreamEvent::status("completed");
    done.event = "done".to_owned();
    while let Some(chunk) = incoming
        .chunk()
        .await
        .map_err(|e| unavailable(e.to_string()))?
    {
        for part in chunk.split_inclusive(|&b| b == b'\n') {
            if line.len() + part.len() > MAX_BYTES {
                return Err(unavailable("SSE line exceeds 1 MiB"));
            }
            line.extend_from_slice(part);
            if !line.ends_with(b"\n") {
                continue;
            }
            let bytes = &line[..line.len() - 1];
            let bytes = bytes.strip_suffix(b"\r").unwrap_or(bytes);
            if let Some(value) = bytes.strip_prefix(b"data:") {
                if !data.is_empty() {
                    data.push(b'\n');
                }
                let value = value.strip_prefix(b" ").unwrap_or(value);
                if data.len() + value.len() > MAX_BYTES {
                    return Err(unavailable("SSE event exceeds 1 MiB"));
                }
                data.extend_from_slice(value);
            } else if bytes.is_empty() && !data.is_empty() {
                let finished = data == b"[DONE]";
                let deltas = if finished {
                    tags.as_mut()
                        .map(OllamaThinkingParser::finish)
                        .unwrap_or_default()
                } else {
                    let payload: Value = serde_json::from_slice(&data)
                        .map_err(|_| unavailable("Invalid SSE payload"))?;
                    translate_delta(payload, &mut done, tags.as_mut())?
                };
                for delta in deltas {
                    let ms = started.elapsed().as_secs_f64() * 1_000.0;
                    done.timings.time_to_first_token_ms.get_or_insert(ms);
                    if delta.event == "answer_delta"
                        && delta.delta.as_deref().is_some_and(|v| !v.trim().is_empty())
                    {
                        done.timings.time_to_first_answer_ms.get_or_insert(ms);
                    }
                    if tx.send(delta).await.is_err() {
                        return Ok(());
                    }
                }
                if finished {
                    let elapsed = started.elapsed();
                    done.latency_ms = Some(elapsed.as_millis() as u64);
                    done.timings
                        .record_elapsed(done.completion_tokens, elapsed.as_secs_f64());
                    let _ = tx.send(done).await;
                    return Ok(());
                }
                data.clear();
            }
            line.clear();
        }
    }
    Err(unavailable("Upstream stream ended before its final event"))
}

pub(super) fn translate_delta(
    payload: Value,
    done: &mut ChatStreamEvent,
    tags: Option<&mut OllamaThinkingParser>,
) -> Result<Vec<ChatStreamEvent>, ProviderError> {
    if !payload.is_object() {
        return Err(unavailable("Invalid SSE payload"));
    }
    if let Some(error) = payload.get("error").filter(|e| !e.is_null()) {
        return Err(unavailable(
            error
                .get("message")
                .and_then(Value::as_str)
                .or_else(|| error.as_str())
                .unwrap_or("Upstream stream failed"),
        ));
    }
    if let Some(usage) = payload.get("usage") {
        done.prompt_tokens = usage
            .get("prompt_tokens")
            .and_then(Value::as_u64)
            .and_then(|n| n.try_into().ok())
            .or(done.prompt_tokens);
        done.completion_tokens = usage
            .get("completion_tokens")
            .and_then(Value::as_u64)
            .and_then(|n| n.try_into().ok())
            .or(done.completion_tokens);
        done.total_tokens = usage
            .get("total_tokens")
            .and_then(Value::as_u64)
            .and_then(|n| n.try_into().ok())
            .or(done.total_tokens);
    }
    done.timings.record_native(&payload);
    if let Some(reason) = payload
        .pointer("/choices/0/finish_reason")
        .and_then(Value::as_str)
    {
        done.message = Some(reason.to_owned());
    }
    let delta = |path| {
        payload
            .pointer(path)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let mut events = Vec::new();
    if let Some(thinking) =
        delta("/choices/0/delta/reasoning_content").or_else(|| delta("/choices/0/delta/reasoning"))
    {
        events.push(ChatStreamEvent::thinking_delta(thinking));
    }
    if let Some(answer) = delta("/choices/0/delta/content") {
        if let Some(parser) = tags {
            events.extend(parser.push(&answer));
        } else {
            events.push(ChatStreamEvent::answer_delta(answer));
        }
    }
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    use tokio_stream::wrappers::ReceiverStream;

    fn response(
        chunks: impl futures_util::Stream<Item = Result<Bytes, std::io::Error>> + Send + 'static,
    ) -> reqwest::Response {
        axum::http::Response::new(reqwest::Body::wrap_stream(chunks)).into()
    }

    #[tokio::test]
    async fn prefill_progress_is_not_an_answer_or_a_first_token() {
        let data = concat!(
            "data: {\"choices\":[{\"delta\":{\"role\":\"assistant\",\"content\":null}}],",
            "\"prompt_progress\":{\"total\":3052,\"processed\":64,\"cache\":3}}\n\n",
            "data: [DONE]\n\n"
        );
        let mut input = axum::http::Response::new(data.to_owned()).into();
        let (tx, mut events) = mpsc::channel(4);
        forward(&mut input, &tx, Instant::now(), true)
            .await
            .unwrap();
        let done = events.recv().await.unwrap();
        assert_eq!(done.event, "done");
        assert!(done.timings.time_to_first_token_ms.is_none());
        assert!(done.timings.time_to_first_answer_ms.is_none());
        assert!(events.try_recv().is_err());
    }

    #[tokio::test]
    async fn fragmented_sse_emits_before_done_and_preserves_native_timings() {
        let (input, chunks) = mpsc::channel(8);
        let (tx, mut events) = mpsc::channel(8);
        let reader = tokio::spawn(async move {
            forward(
                &mut response(ReceiverStream::new(chunks)),
                &tx,
                Instant::now(),
                true,
            )
            .await
        });
        input.send(Ok(Bytes::from_static(b":keepalive\r\n\r\ndata: {\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"reasoning_content\":\"\xc3"))).await.unwrap();
        input
            .send(Ok(Bytes::from_static(b"\xa9\"}}]}\r\n\r")))
            .await
            .unwrap();
        input.send(Ok(Bytes::from_static(b"\n"))).await.unwrap();
        let first = tokio::time::timeout(std::time::Duration::from_secs(2), events.recv())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(first.event, "thinking_delta");
        assert_eq!(first.delta.as_deref(), Some("\u{e9}"));
        input.send(Ok(Bytes::from_static(b"data: {\"choices\":[\ndata: {\"delta\":{\"content\":\"abc\"},\"finish_reason\":\"stop\"}]}\n\ndata: {\"choices\":[],\"usage\":{\"completion_tokens\":4,\"prompt_tokens_details\":{\"cached_tokens\":18}},\"timings\":{\"predicted_per_second\":20}}\n\ndata: [DONE]\n\ndata: [DONE]\n\n"))).await.unwrap();
        let answer = events.recv().await.unwrap();
        assert_eq!(answer.event, "answer_delta");
        assert_eq!(answer.delta.as_deref(), Some("abc"));
        let done = events.recv().await.unwrap();
        assert_eq!(done.event, "done");
        assert_eq!(done.message.as_deref(), Some("stop"));
        assert_eq!(done.completion_tokens, Some(4));
        assert_eq!(done.total_tokens, None);
        assert_eq!(done.prompt_tokens, None);
        assert_eq!(done.timings.generation_tps, Some(20.0));
        assert_eq!(done.timings.cached_prompt_tokens, Some(18));
        assert!(
            done.timings.time_to_first_answer_ms.unwrap()
                >= done.timings.time_to_first_token_ms.unwrap()
        );
        assert!(done.latency_ms.is_some());
        reader.await.unwrap().unwrap();
        assert!(events.recv().await.is_none());
    }

    #[tokio::test]
    async fn split_think_tags_do_not_leak_into_the_answer() {
        let data = ["<thi", "nk>private</th", "ink>public", "<"]
            .map(|text| {
                let json = serde_json::json!({"choices":[{"delta":{"content":text}}]});
                format!("data: {json}\n\n")
            })
            .concat()
            + "data: [DONE]\n\n";
        let mut input = axum::http::Response::new(data).into();
        let (tx, mut events) = mpsc::channel(8);
        forward(&mut input, &tx, Instant::now(), true)
            .await
            .unwrap();
        let thinking = events.recv().await.unwrap();
        assert_eq!(thinking.event, "thinking_delta");
        assert_eq!(thinking.delta.as_deref(), Some("private"));
        assert_eq!(
            events.recv().await.unwrap().delta.as_deref(),
            Some("public")
        );
        assert_eq!(events.recv().await.unwrap().delta.as_deref(), Some("<"));
        assert_eq!(events.recv().await.unwrap().event, "done");
    }

    #[tokio::test]
    async fn invalid_truncated_or_oversized_stream_never_completes() {
        let large = "a".repeat(MAX_BYTES / 2 + 1);
        for (payload, expected) in [
            ("data: {}\n\n".to_owned(), "final event"),
            ("data: {\n\ndata: [DONE]\n\n".to_owned(), "Invalid SSE"),
            (
                "data: {\"error\":{\"message\":\"overloaded\"}}\n\ndata: [DONE]\n\n".to_owned(),
                "overloaded",
            ),
            (format!("data: {large}{large}"), "line exceeds"),
            (format!("data: {large}\ndata: {large}\n\n"), "event exceeds"),
        ] {
            let mut input = axum::http::Response::new(payload).into();
            let (tx, mut events) = mpsc::channel(8);
            let error = forward(&mut input, &tx, Instant::now(), false)
                .await
                .unwrap_err();
            assert!(error.to_string().contains(expected), "{error}");
            assert!(events.try_recv().is_err());
        }
    }
}
