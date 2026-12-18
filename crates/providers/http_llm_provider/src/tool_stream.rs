use std::{collections::BTreeMap, time::Instant};

use mlx_ollama_core::{
    ChatDelta, ChatDeltaCallback, ChatMessage, ChatResponse, MessageRole, ProviderError,
    TokenUsage, ToolCallRequest,
};
use serde_json::{json, Value};

const MAX_EVENT_BYTES: usize = 1024 * 1024;
const MAX_TOOL_CALLS: u64 = 128;

fn malformed(details: impl Into<String>) -> ProviderError {
    ProviderError::Unavailable {
        details: details.into(),
    }
}

#[derive(Default)]
struct ToolFragments {
    id: String,
    name: String,
    arguments: String,
}

#[derive(Default)]
struct Completion {
    content: String,
    reasoning: String,
    tools: BTreeMap<u64, ToolFragments>,
    usage: Option<Value>,
    timings: Option<Value>,
    first_token_ms: Option<f64>,
    first_answer_ms: Option<f64>,
    tool_finish: bool,
}

fn append_fragment(target: &mut String, source: Option<&Value>) -> Result<(), ProviderError> {
    if let Some(fragment) = source.and_then(Value::as_str) {
        if target.len().saturating_add(fragment.len()) > MAX_EVENT_BYTES {
            return Err(malformed("Streamed tool field exceeds 1 MiB"));
        }
        target.push_str(fragment);
    }
    Ok(())
}

impl Completion {
    fn receive(
        &mut self,
        payload: Value,
        elapsed_ms: f64,
        on_delta: ChatDeltaCallback<'_>,
    ) -> Result<(), ProviderError> {
        if !payload.is_object() {
            return Err(malformed("Invalid SSE completion"));
        }
        if let Some(error) = payload.get("error").filter(|error| !error.is_null()) {
            return Err(malformed(
                error
                    .get("message")
                    .and_then(Value::as_str)
                    .or_else(|| error.as_str())
                    .unwrap_or("SSE completion failed"),
            ));
        }
        if let Some(usage) = payload.get("usage").filter(|item| item.is_object()) {
            self.usage = Some(usage.clone());
        }
        if let Some(timings) = payload.get("timings").filter(|item| item.is_object()) {
            self.timings = Some(timings.clone());
        }
        if let Some(reason) = payload
            .pointer("/choices/0/finish_reason")
            .and_then(Value::as_str)
        {
            self.tool_finish = matches!(reason, "tool_calls" | "function_call");
        }
        let delta = |path| {
            payload
                .pointer(path)
                .and_then(Value::as_str)
                .filter(|part| !part.is_empty())
        };
        if let Some(reasoning) = delta("/choices/0/delta/reasoning_content")
            .or_else(|| delta("/choices/0/delta/reasoning"))
        {
            self.first_token_ms.get_or_insert(elapsed_ms);
            self.reasoning.push_str(reasoning);
            on_delta(ChatDelta::Reasoning(reasoning.to_owned()));
        }
        if let Some(content) = delta("/choices/0/delta/content") {
            self.first_token_ms.get_or_insert(elapsed_ms);
            if !content.trim().is_empty() {
                self.first_answer_ms.get_or_insert(elapsed_ms);
            }
            self.content.push_str(content);
            on_delta(ChatDelta::Text(content.to_owned()));
        }
        if let Some(calls) = payload
            .pointer("/choices/0/delta/tool_calls")
            .and_then(Value::as_array)
        {
            for call in calls {
                let index = call
                    .get("index")
                    .and_then(Value::as_u64)
                    .filter(|index| *index < MAX_TOOL_CALLS)
                    .ok_or_else(|| malformed("Invalid streamed tool call index"))?;
                self.first_token_ms.get_or_insert(elapsed_ms);
                let fragments = self.tools.entry(index).or_default();
                append_fragment(&mut fragments.id, call.get("id"))?;
                append_fragment(&mut fragments.name, call.pointer("/function/name"))?;
                append_fragment(
                    &mut fragments.arguments,
                    call.pointer("/function/arguments"),
                )?;
            }
        }
        Ok(())
    }

    fn finish(
        self,
        model_id: String,
        provider: String,
        started: Instant,
    ) -> Result<ChatResponse, ProviderError> {
        let mut tools = Vec::new();
        if self.tool_finish == self.tools.is_empty() {
            return Err(malformed(
                "Upstream did not complete its streamed tool calls",
            ));
        }
        for fragments in self.tools.into_values() {
            let id = if fragments.id.is_empty() {
                uuid::Uuid::new_v4().to_string()
            } else {
                fragments.id
            };
            if fragments.name.trim().is_empty()
                || !serde_json::from_str::<Value>(&fragments.arguments)
                    .is_ok_and(|value| value.is_object())
                || tools
                    .iter()
                    .any(|existing: &ToolCallRequest| existing.id == id)
            {
                return Err(malformed("Invalid completed streamed tool call"));
            }
            tools.push(ToolCallRequest {
                id,
                name: fragments.name,
                arguments: fragments.arguments,
            });
        }
        let number = |field| {
            self.usage
                .as_ref()
                .and_then(|usage| usage.get(field))
                .and_then(Value::as_u64)
                .and_then(|number| usize::try_from(number).ok())
                .unwrap_or_default()
        };
        let message = ChatMessage {
            content: self.content,
            reasoning: (!self.reasoning.is_empty()).then_some(self.reasoning),
            tool_calls: tools,
            ..ChatMessage::text(MessageRole::Assistant, "")
        };
        Ok(ChatResponse {
            model_id,
            provider,
            message,
            usage: TokenUsage {
                prompt_tokens: number("prompt_tokens"),
                completion_tokens: number("completion_tokens"),
                total_tokens: number("total_tokens"),
            },
            latency_ms: started.elapsed().as_millis() as u64,
            raw_output: Some(
                json!({
                    "usage": self.usage,
                    "timings": self.timings,
                    "time_to_first_token_ms": self.first_token_ms,
                    "time_to_first_answer_ms": self.first_answer_ms,
                })
                .to_string(),
            ),
        })
    }
}

/// Collect one OpenAI-compatible completion while forwarding its live deltas.
/// Tool calls are returned only once the final event confirms their completion.
pub async fn collect_openai_stream(
    mut incoming: reqwest::Response,
    model_id: String,
    provider: String,
    started: Instant,
    on_delta: ChatDeltaCallback<'_>,
) -> Result<ChatResponse, ProviderError> {
    let mut line = Vec::new();
    let mut data = Vec::new();
    let mut completion = Completion::default();
    while let Some(chunk) = incoming
        .chunk()
        .await
        .map_err(|e| malformed(e.to_string()))?
    {
        for part in chunk.split_inclusive(|&byte| byte == b'\n') {
            if line.len() + part.len() > MAX_EVENT_BYTES {
                return Err(malformed("SSE line exceeds 1 MiB"));
            }
            line.extend_from_slice(part);
            if !line.ends_with(b"\n") {
                continue;
            }
            let line_body = &line[..line.len() - 1];
            let line_body = line_body.strip_suffix(b"\r").unwrap_or(line_body);
            if let Some(value) = line_body.strip_prefix(b"data:") {
                if !data.is_empty() {
                    data.push(b'\n');
                }
                let value = value.strip_prefix(b" ").unwrap_or(value);
                if data.len() + value.len() > MAX_EVENT_BYTES {
                    return Err(malformed("SSE frame exceeds 1 MiB"));
                }
                data.extend_from_slice(value);
            } else if line_body.is_empty() && !data.is_empty() {
                if data == b"[DONE]" {
                    return completion.finish(model_id, provider, started);
                }
                let payload =
                    serde_json::from_slice(&data).map_err(|_| malformed("Invalid SSE JSON"))?;
                completion.receive(payload, started.elapsed().as_secs_f64() * 1000.0, on_delta)?;
                data.clear();
            }
            line.clear();
        }
    }
    Err(malformed("Upstream ended before the final SSE event"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconstructs_interleaved_tool_calls_and_rejects_truncation() {
        let mut completion = Completion::default();
        for delta in [
            json!({"tool_calls":[{"index":1,"id":"second","function":{"name":"re","arguments":"{\"n\":"}},{"index":0,"id":"first","function":{"name":"look","arguments":"{}"}}]}),
            json!({"tool_calls":[{"index":1,"function":{"name":"ad","arguments":"2}"}}]}),
        ] {
            completion
                .receive(json!({"choices":[{"delta":delta}]}), 3.0, &|_| {})
                .unwrap();
        }
        completion
            .receive(
                json!({"choices":[{"finish_reason":"tool_calls"}]}),
                4.0,
                &|_| {},
            )
            .unwrap();
        let answer = completion
            .finish("m".into(), "p".into(), Instant::now())
            .unwrap();
        assert_eq!(answer.message.tool_calls[0].id, "first");
        assert_eq!(answer.message.tool_calls[1].name, "read");
        assert_eq!(answer.message.tool_calls[1].arguments, r#"{"n":2}"#);

        let mut incomplete = Completion::default();
        incomplete.receive(json!({"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"name":"look","arguments":"{"}}]},"finish_reason":"tool_calls"}]}), 1.0, &|_| {}).unwrap();
        assert!(incomplete
            .finish("m".into(), "p".into(), Instant::now())
            .is_err());
    }
}
