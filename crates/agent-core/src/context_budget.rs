//! Context budget management for long-running local sessions.

use crate::prompt_builder::{
    build_system_prompt, estimate_prompt_tokens, filter_tools, latest_user_text,
    ModelPromptProfile, ModelPromptProfileKind, VerbosityLevel,
};
use crate::tool_catalog::ToolProfileName;
use chrono::{DateTime, Utc};
use mlx_agent_tools::ExecutionMode;
use mlx_ollama_core::{ChatMessage, FunctionDef, MessageRole};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ResponseStyle {
    Normal,
    Short,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContextSummaryArtifact {
    pub id: String,
    pub session_id: String,
    pub title: String,
    pub content: String,
    pub created_at: DateTime<Utc>,
    pub source_message_count: usize,
    #[serde(default)]
    pub metadata: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContextBudgetTelemetry {
    pub session_id: String,
    pub provider_id: String,
    pub model_id: String,
    pub model_profile: String,
    pub tool_profile: String,
    pub max_prompt_tokens: usize,
    pub prompt_tokens_estimate: usize,
    pub prompt_tokens_before_compression: usize,
    pub history_messages_total: usize,
    pub history_messages_used: usize,
    pub summarized_messages: usize,
    pub summary_entries: usize,
    pub tools_considered: usize,
    pub tools_in_prompt: usize,
    pub critical: bool,
    pub response_style: ResponseStyle,
    pub last_updated: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct ContextBudgetInput<'a> {
    pub session_id: &'a str,
    pub provider_id: &'a str,
    pub model_id: &'a str,
    pub tool_profile: ToolProfileName,
    pub execution_mode: ExecutionMode,
    pub profile: &'a ModelPromptProfile,
    pub system_prompt_override: Option<&'a str>,
    pub conversation: &'a [ChatMessage],
    pub skill_summaries: &'a [String],
    pub tools: &'a [FunctionDef],
    pub aggressive_tool_filtering: bool,
}

#[derive(Debug, Clone)]
pub struct ContextBudgetOutput {
    pub messages: Vec<ChatMessage>,
    pub tools: Vec<FunctionDef>,
    pub estimated_prompt_tokens: usize,
    pub telemetry: ContextBudgetTelemetry,
    pub summary_artifacts: Vec<ContextSummaryArtifact>,
    pub response_style: ResponseStyle,
}

#[derive(Debug, Default)]
pub struct ContextBudgetManager;

impl ContextBudgetManager {
    pub fn build(&self, input: ContextBudgetInput<'_>) -> ContextBudgetOutput {
        let active_start = input
            .conversation
            .iter()
            .rposition(|message| message.role == MessageRole::User)
            .unwrap_or(0);
        self.build_for_turn(input, active_start)
    }

    pub(crate) fn build_for_turn(
        &self,
        input: ContextBudgetInput<'_>,
        active_start: usize,
    ) -> ContextBudgetOutput {
        let active = &input.conversation[active_start..];
        let visual = active.iter().any(|message| !message.images.is_empty());
        // Slice at a turn boundary before cloning the older images and tool payloads.
        let start = input
            .profile
            .history_start(input.conversation, active_start);
        let mut working_history = input.conversation[start..].to_vec();
        let max_tokens = input.profile.max_tokens_prompt.max(256);
        let keep_recent = keep_recent_messages(input.profile.kind).max(active.len());
        let chunk_size = compression_chunk_size(input.profile.kind);
        let mut max_tools = input.profile.max_tools_in_prompt.max(1);
        let mut summary_artifacts = Vec::new();
        let now = Utc::now();

        let build = |history: &[ChatMessage], count, style| {
            build_prompt_candidate(history, &input, count, style, visual)
        };
        let initial = build(&working_history, max_tools, ResponseStyle::Normal);
        let prompt_tokens_before_compression = initial
            .estimated_prompt_tokens
            .saturating_add(estimate_prompt_tokens(&input.conversation[..start], &[]));

        let mut final_candidate = initial;
        let mut response_style = ResponseStyle::Normal;

        for _ in 0..64 {
            let headroom = max_tokens.saturating_sub(final_candidate.estimated_prompt_tokens);
            let critical = headroom <= critical_headroom(input.profile.kind);
            if final_candidate.estimated_prompt_tokens <= max_tokens {
                if critical && max_tools > 2 {
                    max_tools = 2;
                    response_style = ResponseStyle::Short;
                    final_candidate = build(&working_history, max_tools, response_style);
                    continue;
                }
                if critical {
                    response_style = ResponseStyle::Short;
                    final_candidate = build(&working_history, max_tools, response_style);
                }
                break;
            }

            if let Some(artifact) = compress_oldest_history_chunk(
                &mut working_history,
                input.session_id,
                keep_recent,
                chunk_size,
                now,
            ) {
                summary_artifacts.push(artifact);
                response_style = ResponseStyle::Short;
                final_candidate = build(&working_history, max_tools, response_style);
                continue;
            }

            if max_tools > 1 {
                max_tools -= 1;
                response_style = ResponseStyle::Short;
                final_candidate = build(&working_history, max_tools, response_style);
                continue;
            }

            break;
        }

        force_fit_candidate(&mut final_candidate, max_tokens, active.len(), visual);
        if repair_tool_pairs(&mut final_candidate.messages) {
            final_candidate.estimated_prompt_tokens =
                estimate_prompt_tokens(&final_candidate.messages, &final_candidate.tools);
        }

        let critical = final_candidate.estimated_prompt_tokens
            >= max_tokens.saturating_sub(critical_headroom(input.profile.kind));

        let telemetry = ContextBudgetTelemetry {
            session_id: input.session_id.to_string(),
            provider_id: input.provider_id.to_string(),
            model_id: input.model_id.to_string(),
            model_profile: model_profile_name(input.profile.kind).to_string(),
            tool_profile: input.tool_profile.as_str().to_string(),
            max_prompt_tokens: max_tokens,
            prompt_tokens_estimate: final_candidate.estimated_prompt_tokens,
            prompt_tokens_before_compression,
            history_messages_total: input.conversation.len(),
            history_messages_used: final_candidate.messages.len().saturating_sub(1),
            summarized_messages: input
                .conversation
                .len()
                .saturating_sub(start + working_history.len())
                + summary_artifacts.len(),
            summary_entries: summary_artifacts.len(),
            tools_considered: input.tools.len(),
            tools_in_prompt: final_candidate.tools.len(),
            critical,
            response_style,
            last_updated: now,
        };

        ContextBudgetOutput {
            messages: final_candidate.messages,
            tools: final_candidate.tools,
            estimated_prompt_tokens: final_candidate.estimated_prompt_tokens,
            telemetry,
            summary_artifacts,
            response_style,
        }
    }
}

struct PromptCandidate {
    messages: Vec<ChatMessage>,
    tools: Vec<FunctionDef>,
    estimated_prompt_tokens: usize,
}

fn build_prompt_candidate(
    conversation: &[ChatMessage],
    input: &ContextBudgetInput<'_>,
    max_tools: usize,
    response_style: ResponseStyle,
    visual: bool,
) -> PromptCandidate {
    let tools = filter_tools(
        input.tools,
        input.execution_mode,
        latest_user_text(conversation),
        max_tools,
        input.profile.max_tool_description_chars,
        input.aggressive_tool_filtering || input.profile.kind != ModelPromptProfileKind::RemoteFull,
    );

    let mut system_override = input.system_prompt_override;
    if visual && tools.iter().any(|tool| tool.name == "read_file") {
        system_override = system_override.filter(|s| !s.trim().is_empty()).or(Some(
            "The image is already visible. Use the available tools for external data. When a file is requested, call the file tool before replying. Report its result with the visual observation.",
        ));
    }
    let system_prompt = build_budgeted_system_prompt(
        input.execution_mode,
        input.profile.verbosity_level,
        system_override,
        input.skill_summaries,
        input.profile.max_skill_summaries,
        input.profile.max_skill_summary_chars,
        response_style,
    );

    let mut messages = Vec::with_capacity(conversation.len() + 1);
    messages.push(ChatMessage::text(MessageRole::System, system_prompt));
    messages.extend_from_slice(conversation);

    if visual && !tools.is_empty() {
        messages[0].content.push('\n');
        messages[0]
            .content
            .push_str(crate::prompt_builder::VISION_TOOL_RULES);
    }
    let estimated_prompt_tokens = estimate_prompt_tokens(&messages, &tools);

    PromptCandidate {
        messages,
        tools,
        estimated_prompt_tokens,
    }
}

fn force_fit_candidate(
    candidate: &mut PromptCandidate,
    max_tokens: usize,
    active_len: usize,
    visual: bool,
) {
    while candidate.estimated_prompt_tokens > max_tokens && candidate.tools.len() > 1 {
        candidate.tools.pop();
        candidate.estimated_prompt_tokens =
            estimate_prompt_tokens(&candidate.messages, &candidate.tools);
    }

    while candidate.estimated_prompt_tokens > max_tokens
        && candidate.messages.len() > 1 + active_len
    {
        let active_start = candidate.messages.len() - active_len;
        let end = (2..active_start)
            .find(|&idx| candidate.messages[idx].role == MessageRole::User)
            .unwrap_or(active_start);
        candidate.messages.drain(1..end);
        candidate.estimated_prompt_tokens =
            estimate_prompt_tokens(&candidate.messages, &candidate.tools);
    }

    while candidate.estimated_prompt_tokens > max_tokens && !visual && !candidate.tools.is_empty() {
        candidate.tools.pop();
        candidate.estimated_prompt_tokens =
            estimate_prompt_tokens(&candidate.messages, &candidate.tools);
    }

    if candidate.estimated_prompt_tokens <= max_tokens {
        return;
    }

    // Último recurso. Antes, cada mensagem era esmagada para 96 caracteres fixos,
    // independentemente do budget disponível — um pedido de 14k tokens virava 158 e a
    // pergunta do usuário, que costuma vir no fim do texto, sumia junto. Agora o espaço
    // que sobra é repartido, com a fatia maior para a mensagem mais recente, e o corte
    // preserva as duas pontas.
    let tail_count = candidate.messages.len().saturating_sub(1);
    if tail_count == 0 {
        return;
    }

    // Reserve the schema, image, call arguments and envelope before trimming text.
    let content_tokens = candidate.messages[1..]
        .iter()
        .map(|m| {
            m.content
                .chars()
                .count()
                .div_ceil(CHARS_PER_TOKEN_APPROX)
                .saturating_sub(1)
        })
        .sum::<usize>();
    let overhead = candidate
        .estimated_prompt_tokens
        .saturating_sub(content_tokens);
    let mut remaining = max_tokens.saturating_sub(overhead);
    for (idx, message) in candidate.messages.iter_mut().enumerate().skip(1) {
        let share = if idx == tail_count {
            remaining
        } else {
            remaining / (tail_count - idx + 2)
        };
        // Let the caller reject impossible budgets instead of silently erasing the task.
        let max_chars = (share * CHARS_PER_TOKEN_APPROX).max(96);
        if message.content.chars().count() > max_chars {
            message.content = compact_preview_keeping_ends(&message.content, max_chars);
        }
        remaining = remaining.saturating_sub(
            message
                .content
                .chars()
                .count()
                .div_ceil(CHARS_PER_TOKEN_APPROX),
        );
    }
    candidate.estimated_prompt_tokens =
        estimate_prompt_tokens(&candidate.messages, &candidate.tools);
}

const CHARS_PER_TOKEN_APPROX: usize = 4;

// Strict providers reject calls and results separated by a context cut.
fn repair_tool_pairs(messages: &mut Vec<ChatMessage>) -> bool {
    let mut changed = false;
    let mut pending = std::collections::HashSet::new();
    for i in 0..messages.len() {
        let (message, rest) = messages[i..].split_first_mut().unwrap();
        if message.role != MessageRole::Assistant || message.tool_calls.is_empty() {
            continue;
        }
        let count = message.tool_calls.len();
        message.tool_calls.retain(|call| {
            rest.iter()
                .take_while(|reply| reply.role == MessageRole::Tool)
                .any(|reply| reply.tool_call_id.as_ref() == Some(&call.id))
        });
        changed |= message.tool_calls.len() != count;
    }
    let len = messages.len();
    messages.retain(|message| {
        if message.role == MessageRole::Tool {
            return message
                .tool_call_id
                .as_ref()
                .is_some_and(|id| pending.remove(id));
        }
        pending.clear();
        if message.role == MessageRole::Assistant {
            pending.extend(message.tool_calls.iter().map(|call| call.id.clone()));
            return !pending.is_empty()
                || !message.content.trim().is_empty()
                || !message.images.is_empty();
        }
        true
    });
    changed || messages.len() != len
}

fn compress_oldest_history_chunk(
    history: &mut Vec<ChatMessage>,
    session_id: &str,
    keep_recent: usize,
    chunk_size: usize,
    created_at: DateTime<Utc>,
) -> Option<ContextSummaryArtifact> {
    if history.len() <= keep_recent.saturating_add(1) {
        return None;
    }

    let available = history.len().saturating_sub(keep_recent);
    // A tool result and its assistant call must always stay on the same side.
    let end = (2..=available.min(chunk_size.max(2)))
        .rev()
        .find(|&idx| history[idx].role == MessageRole::User)?;

    let chunk = history.drain(0..end).collect::<Vec<_>>();
    let summary = summarize_messages(&chunk);
    let title = format!("Session {} summary ({end} msgs)", session_id);
    let id = summary_id(session_id, &summary);

    history.insert(
        0,
        ChatMessage::text(
            MessageRole::Assistant,
            format!(
                "[history-summary:{id}] {summary}\nUse audit/session history for exact details."
            ),
        ),
    );

    Some(ContextSummaryArtifact {
        id,
        session_id: session_id.to_string(),
        title,
        content: summary,
        created_at,
        source_message_count: end,
        metadata: std::collections::BTreeMap::from([(
            "kind".to_string(),
            "history_summary".to_string(),
        )]),
    })
}

fn summarize_messages(messages: &[ChatMessage]) -> String {
    let mut parts = Vec::new();
    parts.push(format!(
        "Earlier context compressed from {} messages.",
        messages.len()
    ));

    for message in messages.iter().take(8) {
        let role = match message.role {
            MessageRole::System => "system",
            MessageRole::User => "user",
            MessageRole::Assistant => "assistant",
            MessageRole::Tool => "tool",
        };
        let detail = if !message.tool_calls.is_empty() {
            let names = message
                .tool_calls
                .iter()
                .map(|call| call.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            format!("requested tools: {names}")
        } else {
            compact_preview(&message.content, 120)
        };
        if !detail.is_empty() {
            parts.push(format!("{role}: {detail}"));
        }
    }

    parts.join(" ")
}

fn build_budgeted_system_prompt(
    mode: ExecutionMode,
    verbosity: VerbosityLevel,
    system_override: Option<&str>,
    skill_summaries: &[String],
    max_skill_summaries: usize,
    max_skill_summary_chars: usize,
    response_style: ResponseStyle,
) -> String {
    let mut prompt = build_system_prompt(
        mode,
        verbosity,
        system_override,
        skill_summaries,
        max_skill_summaries,
        max_skill_summary_chars,
    );

    if matches!(response_style, ResponseStyle::Short) {
        prompt.push_str(
            "\nBudget directive: prefer short answers, avoid repetition, and only request tools when necessary.",
        );
    }

    prompt
}

/// Como `compact_preview`, mas descartando o **meio** em vez do fim.
///
/// Usado para conteúdo de mensagem, onde a instrução costuma estar na última linha.
fn compact_preview_keeping_ends(value: &str, max_chars: usize) -> String {
    let compact = value.split_whitespace().collect::<Vec<_>>().join(" ");
    let chars = compact.chars().collect::<Vec<_>>();
    if chars.len() <= max_chars {
        return compact;
    }

    const ELISION: &str = " [...omitido...] ";
    let elision_len = ELISION.chars().count();
    if max_chars <= elision_len + 8 {
        return compact_preview(&compact, max_chars);
    }

    let usable = max_chars - elision_len;
    let head_len = (usable * 2 / 5).max(1);
    let tail_len = usable - head_len;
    let head = chars[..head_len].iter().collect::<String>();
    let tail = chars[chars.len() - tail_len..].iter().collect::<String>();
    format!("{head}{ELISION}{tail}")
}

fn compact_preview(value: &str, max_chars: usize) -> String {
    let compact = value.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.chars().count() <= max_chars {
        return compact;
    }
    let mut out = compact
        .chars()
        .take(max_chars.saturating_sub(3))
        .collect::<String>();
    out.push_str("...");
    out
}

fn summary_id(session_id: &str, content: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(session_id.as_bytes());
    hasher.update(b":");
    hasher.update(content.as_bytes());
    let digest = hasher.finalize();
    let mut out = String::from("mem-");
    for byte in digest.into_iter().take(8) {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn keep_recent_messages(kind: ModelPromptProfileKind) -> usize {
    match kind {
        ModelPromptProfileKind::SmallLocal => 4,
        ModelPromptProfileKind::MidLocal => 6,
        ModelPromptProfileKind::LargeLocal => 8,
        ModelPromptProfileKind::RemoteFull => 12,
    }
}

fn compression_chunk_size(kind: ModelPromptProfileKind) -> usize {
    match kind {
        ModelPromptProfileKind::SmallLocal => 6,
        ModelPromptProfileKind::MidLocal => 8,
        ModelPromptProfileKind::LargeLocal => 10,
        ModelPromptProfileKind::RemoteFull => 12,
    }
}

fn critical_headroom(kind: ModelPromptProfileKind) -> usize {
    match kind {
        ModelPromptProfileKind::SmallLocal => 96,
        ModelPromptProfileKind::MidLocal => 128,
        ModelPromptProfileKind::LargeLocal => 192,
        ModelPromptProfileKind::RemoteFull => 256,
    }
}

fn model_profile_name(kind: ModelPromptProfileKind) -> &'static str {
    match kind {
        ModelPromptProfileKind::SmallLocal => "small_local",
        ModelPromptProfileKind::MidLocal => "mid_local",
        ModelPromptProfileKind::LargeLocal => "large_local",
        ModelPromptProfileKind::RemoteFull => "remote_full",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prompt_builder::{ModelPromptProfile, ModelPromptProfileKind};

    fn mk_message(role: MessageRole, content: &str) -> ChatMessage {
        ChatMessage::text(role, content.to_string())
    }

    #[test]
    fn drops_only_unpaired_calls_after_history_trimming() {
        let mut call = mk_message(MessageRole::Assistant, "Checking");
        for id in ["lost", "kept"] {
            call.tool_calls.push(mlx_ollama_core::ToolCallRequest {
                id: id.into(),
                name: "list_dir".into(),
                arguments: "{}".into(),
            });
        }
        let mut messages = vec![
            ChatMessage::tool_result("orphan", "old"),
            call,
            ChatMessage::tool_result("kept", "result"),
            ChatMessage::tool_result("kept", "duplicate"),
        ];
        assert!(repair_tool_pairs(&mut messages));
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].tool_calls.len(), 1);
        assert_eq!(messages[0].tool_calls[0].id, "kept");
        assert!(!repair_tool_pairs(&mut messages));
    }

    fn mk_tool(name: &str) -> FunctionDef {
        FunctionDef {
            name: name.to_string(),
            description: format!("tool {name}"),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string"}
                }
            }),
        }
    }

    #[test]
    fn keeps_the_active_image_and_tool_exchange_when_history_is_tight() {
        use mlx_ollama_core::{ChatImage, ToolCallRequest};
        let profile = ModelPromptProfile::for_kind(ModelPromptProfileKind::LargeLocal)
            .apply_overrides(Some(1800), Some(3), Some(1));
        let mut user = mk_message(MessageRole::User, "read my image");
        user.images.push(ChatImage {
            mime: "image/png".into(),
            data: "image".into(),
        });
        let mut call = mk_message(MessageRole::Assistant, "");
        call.tool_calls.push(ToolCallRequest {
            id: "ok".into(),
            name: "read_file".into(),
            arguments: r#"{"path":"sample.txt"}"#.into(),
        });
        let mut history = vec![
            mk_message(MessageRole::User, "old request"),
            call.clone(),
            ChatMessage::tool_result("ok", "old output"),
            user.clone(),
            call.clone(),
            ChatMessage::tool_result("ok", format!("begin {} end", "filler ".repeat(1000))),
        ];
        let build = |history: &[ChatMessage], mode| {
            ContextBudgetManager.build(ContextBudgetInput {
                session_id: "test",
                provider_id: "strata",
                model_id: "model",
                tool_profile: ToolProfileName::Coding,
                execution_mode: mode,
                profile: &profile,
                system_prompt_override: None,
                conversation: history,
                skill_summaries: &[],
                tools: &[mk_tool("read_file")],
                aggressive_tool_filtering: true,
            })
        };
        let result = build(&history, ExecutionMode::ReadOnly);
        assert!(result.estimated_prompt_tokens <= 1800);
        assert_eq!(result.messages.len(), 4);
        assert_eq!(result.messages[1], user);
        assert_eq!(result.messages[2], call);
        assert_eq!(result.messages[3].tool_call_id.as_deref(), Some("ok"));
        assert!(result.messages[3].content.starts_with("begin"));
        assert!(result.messages[3].content.ends_with("end"));
        let rules = crate::prompt_builder::VISION_TOOL_RULES;
        assert!(result.messages[0].content.contains(rules));
        assert!(result.messages[0]
            .content
            .contains("The image is already visible"));
        assert!(!build(&history, ExecutionMode::Locked).messages[0]
            .content
            .contains(rules));
        history.push(mk_message(MessageRole::User, "new question"));
        assert!(!build(&history, ExecutionMode::ReadOnly).messages[0]
            .content
            .contains(rules));
    }

    #[test]
    fn compresses_long_history_without_exceeding_budget() {
        let profile = ModelPromptProfile::for_kind(ModelPromptProfileKind::SmallLocal)
            .apply_overrides(Some(320), Some(100), Some(4));
        let mut conversation = Vec::new();
        for idx in 0..120 {
            let role = if idx % 2 == 0 {
                MessageRole::User
            } else {
                MessageRole::Assistant
            };
            conversation.push(mk_message(
                role,
                "This is a deliberately long message that should be summarized when the context budget gets tight.",
            ));
        }

        let manager = ContextBudgetManager;
        let output = manager.build(ContextBudgetInput {
            session_id: "sess-1",
            provider_id: "ollama",
            model_id: "qwen2.5:7b",
            tool_profile: ToolProfileName::Coding,
            execution_mode: ExecutionMode::Full,
            profile: &profile,
            system_prompt_override: None,
            conversation: &conversation,
            skill_summaries: &[],
            tools: &[mk_tool("read_file"), mk_tool("exec"), mk_tool("write_file")],
            aggressive_tool_filtering: true,
        });

        assert!(output.estimated_prompt_tokens <= profile.max_tokens_prompt);
        assert!(!output.summary_artifacts.is_empty());
        assert!(matches!(output.response_style, ResponseStyle::Short));
    }

    /// Regressão: uma única mensagem enorme era esmagada para 96 caracteres fixos,
    /// descartando o fim — que é onde fica a pergunta quando se cola um texto antes dela.
    #[test]
    fn single_huge_message_keeps_the_trailing_question() {
        let profile = ModelPromptProfile::for_kind(ModelPromptProfileKind::SmallLocal);
        let filler = "lorem ipsum dolor sit amet consectetur adipiscing elit. ".repeat(700);
        let message = format!("Contexto irrelevante:\n{filler}\nAgora responda: quanto e 17 + 25?");

        let manager = ContextBudgetManager;
        let output = manager.build(ContextBudgetInput {
            session_id: "sess-huge",
            provider_id: "ollama",
            model_id: "qwen2.5:7b",
            tool_profile: ToolProfileName::Coding,
            execution_mode: ExecutionMode::Full,
            profile: &profile,
            system_prompt_override: None,
            conversation: &[mk_message(MessageRole::User, &message)],
            skill_summaries: &[],
            tools: &[mk_tool("read_file")],
            aggressive_tool_filtering: true,
        });

        let user_content = output
            .messages
            .iter()
            .find(|m| matches!(m.role, MessageRole::User))
            .map(|m| m.content.clone())
            .unwrap_or_default();

        assert!(
            user_content.contains("17 + 25"),
            "a pergunta final foi descartada. conteudo: {user_content:?}"
        );
        assert!(output.estimated_prompt_tokens <= profile.max_tokens_prompt);
    }
}
