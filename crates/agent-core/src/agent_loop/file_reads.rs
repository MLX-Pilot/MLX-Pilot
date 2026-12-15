use std::path::Path;

use mlx_ollama_core::{ChatImage, ToolCallRequest};

#[derive(Debug, Default, PartialEq)]
pub(super) enum ReadPlan {
    #[default]
    Normal,
    NoTools,
    Ask,
    Files(Vec<String>),
    Image {
        plural: bool,
    },
    Pattern {
        extension: String,
        separator: char,
    },
}

fn relative(path: &str) -> &Path {
    let path = Path::new(path);
    path.strip_prefix(".").unwrap_or(path)
}

fn push_path(paths: &mut Vec<String>, path: &str) {
    if !paths.iter().any(|p| relative(p) == relative(path)) {
        paths.push(path.to_owned());
    }
}

fn filenames(input: &str) -> Option<Vec<String>> {
    let mut rest = input;
    let mut paths = Vec::new();
    let mut previous = "";
    let mut previous_path = false;
    while !rest.is_empty() {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || ",;:".contains(c));
        let Some(first) = rest.chars().next() else {
            break;
        };
        let prefix = &input[..input.len() - rest.len()];
        let quoted = matches!(first, '"' | '\'' | '`');
        let word;
        if quoted {
            (word, rest) = rest[1..].split_once(first)?;
            rest = rest.trim_start_matches(['.', '!', '?']);
        } else {
            let end = rest
                .find(|c: char| c.is_whitespace() || ",;".contains(c))
                .unwrap_or(rest.len());
            word = rest[..end].trim_end_matches(['.', '?', '!', ':']);
            rest = &rest[end..];
        }
        if !quoted && matches!(word.to_lowercase().as_str(), "ou" | "or" | "versus") {
            return None;
        }
        let path = Path::new(word);
        let is_path = path.extension().is_some_and(|e| !e.is_empty());
        if is_path {
            if paths.is_empty() && !target_prefix(prefix) {
                return None;
            }
            if word.contains(['*', '?', ':', '<', '>', '|', '"', '`'])
                || word.chars().any(char::is_control)
                || !paths.is_empty()
                    && !previous_path
                    && !matches!(
                        previous.to_lowercase().as_str(),
                        "and" | "e" | "also" | "também" | "leia" | "read" | "&"
                    )
            {
                return None;
            }
            push_path(&mut paths, word);
        }
        previous = word;
        previous_path = is_path;
    }
    Some(paths)
}

// Do not interpret a destination, an example or the last word of an unquoted name as a source.
fn target_prefix(prefix: &str) -> bool {
    let lower = prefix.trim_end_matches([' ', ':', '\n']).to_lowercase();
    if has_word(
        &lower,
        "destino destination exemplo example grave salve escreva write save output",
    ) {
        return false;
    }
    let last = lower
        .split_whitespace()
        .next_back()
        .unwrap_or_default()
        .trim_matches('`');
    matches!(
        last,
        "leia"
            | "ler"
            | "abra"
            | "open"
            | "read"
            | "arquivo"
            | "arquivos"
            | "file"
            | "files"
            | "read_file"
    ) || [
        "filename is",
        "file name is",
        "arquivo é",
        "arquivo e",
        "nome é",
        "contents of",
        "what is in",
        "what's in",
        "conteúdo de",
        "read_file on",
        "read_file exactly once on",
        "read_file once on",
        "read_file em",
        "read_file para",
        "read_file no",
    ]
    .iter()
    .any(|suffix| lower.ends_with(suffix))
}

fn has_word(input: &str, terms: &str) -> bool {
    input
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .any(|word| terms.split_whitespace().any(|term| word == term))
}

fn has_any(input: &str, terms: &[&str]) -> bool {
    terms.iter().any(|term| input.contains(term))
}

// A limit on subsequent calls does not negate the initial instruction.
fn no_more_tools(sentence: &str) -> bool {
    let clause = sentence
        .rsplit(", ")
        .next()
        .unwrap_or(sentence)
        .trim_end_matches('.');
    matches!(
        clause,
        "do not call any tool again"
            | "don't call any tool again"
            | "do not call any more tools"
            | "do not use any more tools"
            | "não chame mais ferramentas"
            | "não chame nenhuma ferramenta novamente"
    )
}

pub(super) fn stop_after_read(input: &str) -> bool {
    input.to_lowercase().split(". ").skip(1).any(no_more_tools)
}

#[cfg(any(windows, test))]
pub(super) fn filename_transcription(request: &str) -> bool {
    let lower = request.to_lowercase();
    has_word(&lower, "transcreva transcribe")
        && has_word(&lower, "nome nomes name names filename filenames")
        && has_word(&lower, "arquivo arquivos file files filename filenames")
}

#[derive(Debug, PartialEq)]
pub(super) enum DigitHint {
    Together,
    Separate,
}

pub(super) fn digit_hint(request: &str) -> Option<DigitHint> {
    let lower = request.to_lowercase();
    if !has_word(&lower, "digits dígitos digitos")
        || !has_word(
            &lower,
            "image images screenshot imagem imagens foto figura picture",
        )
        || has_word(&lower, "sum soma calculate calcule")
    {
        None
    } else if has_word(
        &lower,
        "separate separated individually spaces comma commas hyphens split \
        separados separadamente individualmente espaços vírgula vírgulas hífens",
    ) {
        Some(DigitHint::Separate)
    } else if has_word(&lower, "number número numero") {
        None
    } else {
        Some(DigitHint::Together)
    }
}

#[cfg(any(windows, test))]
pub(super) fn digit_sequence(lines: &[(String, String)]) -> Option<String> {
    let [(_, line)] = lines else { return None };
    let digits = line.trim();
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(
        digits
            .chars()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join(", "),
    )
}

pub(super) const PT: &str = "Quais arquivos do workspace devo ler? Digite o caminho relativo exato de cada um. Ainda não abri nenhum arquivo.";
pub(super) const EN: &str = "Which workspace files should I read? Please type each exact relative path. I haven't opened any files.";

impl ReadPlan {
    pub(super) fn for_turn(input: &str, previous: Option<&str>) -> Self {
        // A bare path answers our own question only in the immediately following turn.
        if matches!(previous, Some(PT | EN))
            && !input.is_empty()
            && input.split_whitespace().all(|word| {
                let name = word.trim_end_matches(',');
                matches!(name, "and" | "e") || Path::new(name).extension().is_some()
            })
        {
            return Self::parse(&format!("Read {input}"));
        }
        Self::parse(input)
    }

    // Only the current, unexpanded user request can require a workspace read.
    pub(super) fn parse(input: &str) -> Self {
        let input = input.trim();
        let lower = input.to_lowercase();
        let action = [
            "por favor, ",
            "por favor ",
            "please ",
            "pode ",
            "could you ",
            "can you ",
        ]
        .iter()
        .find_map(|p| lower.strip_prefix(p))
        .unwrap_or(&lower);
        let tool = action.split(". ").any(|sentence| {
            let mut words = sentence.split_whitespace();
            let mut verb = words.next();
            if matches!(verb, Some("first" | "primeiro" | "please")) {
                verb = words.next();
            }
            matches!(verb, Some("call" | "use" | "chame" | "invoke"))
                && words
                    .take(3)
                    .any(|w| w.trim_matches(['`', ',', '.']) == "read_file")
        });
        let direct = [
            "leia ",
            "ler ",
            "abra ",
            "read ",
            "open ",
            "qual o conteúdo ",
            "qual é o conteúdo ",
            "mostre o conteúdo ",
            "what is in ",
            "what's in ",
            "show the contents of ",
            "what are the contents of ",
        ]
        .iter()
        .any(|p| action.starts_with(p))
            || ((action.starts_with("confira ") || action.starts_with("check "))
                && !action.contains(['"', '\'', ':', '\n', '?', '`'])
                && has_any(action, &[" e leia ", " and read "]));
        let visual = has_word(
            action,
            "imagem imagens image images screenshot captura figura foto picture",
        );
        let file = has_word(
            action,
            "arquivo arquivos ficheiro file files caminho path filename filenames read_file",
        );
        if has_any(
            action,
            &[
                "não leia",
                "nao leia",
                "não abra",
                "sem usar ferramentas",
                "sem acessar",
                "do not read",
                "don't read",
                "without tools",
                "do not use tools",
                "não use ferramentas",
                "não use nenhuma ferramenta",
            ],
        ) || (visual && !tool && has_word(action, "transcreva transcribe"))
        {
            return Self::NoTools;
        }
        // Reading text in a picture and opening a workspace file are different operations.
        if direct
            && visual
            && !tool
            && !action.contains("read_file")
            && !has_any(
                action,
                &[" e ", " and ", "cujo nome", "cujos nomes", "whose name"],
            )
            && !has_word(
                action,
                "indicado indicados shown listed indicated exibido exibidos mostrado mostrados",
            )
            && has_any(
                action,
                &[
                    " na imagem",
                    " in the image",
                    " in this screenshot",
                    " from the image",
                    "no anexo",
                    "from the attached",
                ],
            )
        {
            return if file && !has_any(action, &["only", "apenas", "somente"]) {
                Self::Ask
            } else {
                Self::NoTools
            };
        }
        if !tool && !direct {
            return Self::Normal;
        }
        if action.split(". ").enumerate().any(|(i, sentence)| {
            (i == 0 || !no_more_tools(sentence))
                && (has_word(sentence, "não nao nunca sem not never without unless if se")
                    || has_any(sentence, &["don't", "don’t"]))
        }) {
            return Self::Normal;
        }
        let Some(paths) = filenames(input) else {
            return Self::Ask;
        };
        let plural = has_word(action, "arquivos ficheiros files filenames nomes");
        if !paths.is_empty() {
            if plural && paths.len() == 1
                || has_any(
                    action,
                    &[
                        "o outro arquivo",
                        "the other file",
                        "e o da imagem",
                        "and the one in",
                        "e outro arquivo",
                        "and another",
                        " or the ",
                        "e o arquivo da imagem",
                    ],
                )
            {
                return Self::Ask;
            }
            return Self::Files(paths);
        }
        if has_any(
            action,
            &["esse arquivo", "aquele arquivo", "that file", "this file"],
        ) && !visual
        {
            return Self::Ask;
        }
        if direct
            && !visual
            && has_any(
                action,
                &["aquele", "um deles", "one of them", "the other one"],
            )
        {
            return Self::Ask;
        }
        if !file && !tool {
            return if visual { Self::NoTools } else { Self::Normal };
        }
        if !visual
            || !has_any(
                action,
                &[
                    "nome",
                    "name",
                    "arquivo da imagem",
                    "arquivos da imagem",
                    "indicado",
                    "shown",
                    "listed",
                    "appears",
                    "indicated",
                    "exibido",
                    "mostrado",
                ],
            )
        {
            return Self::Ask;
        }
        if has_word(action, "digits dígitos número number") && has_word(action, "cor color") {
            let Some(ext) = action
                .split_whitespace()
                .find_map(|s| s.trim_end_matches(['.', ',']).strip_prefix('.'))
            else {
                return Self::Ask;
            };
            let Some((before, after, separator)) = [
                ("underscore", '_'),
                ("sublinhado", '_'),
                (" _ ", '_'),
                ("hyphen", '-'),
                ("hífen", '-'),
                (" - ", '-'),
            ]
            .iter()
            .find_map(|(marker, sep)| action.split_once(marker).map(|(l, r)| (l, r, *sep))) else {
                return Self::Ask;
            };
            if plural
                || !text_extension(ext)
                || !has_word(
                    before.rsplit(". ").next().unwrap_or(""),
                    "digits dígitos número number",
                )
                || !has_word(after, "color cor")
            {
                return Self::Ask;
            }
            return Self::Pattern {
                extension: ext.into(),
                separator,
            };
        }
        Self::Image { plural }
    }

    pub(super) fn required(&self) -> bool {
        matches!(self, Self::Files(paths) if !paths.is_empty())
    }

    // Preflight the whole batch. A valid prefix never authorizes an extra call.
    pub(super) fn after_calls(&self, calls: &[ToolCallRequest]) -> Option<Self> {
        if calls.is_empty() {
            return None;
        }
        let Self::Files(paths) = self else {
            return None;
        };
        if calls.len() > paths.len() {
            return None;
        }
        let mut pending = paths.clone();
        for (i, call) in calls.iter().enumerate() {
            if calls[..i].iter().any(|c| c.id == call.id) {
                return None;
            }
            let path = read_path(call)?;
            let index = pending
                .iter()
                .position(|p| relative(p) == relative(&path))?;
            pending.remove(index);
        }
        Some(Self::Files(pending))
    }
}

// A filename copied from the image is not the code requested from the file.
pub(super) fn echoed_filename(
    request: &str,
    turn: &[mlx_ollama_core::ChatMessage],
    answer: &str,
) -> bool {
    let [.., assistant, result] = turn else {
        return false;
    };
    let [call] = assistant.tool_calls.as_slice() else {
        return false;
    };
    let answer = answer.trim().trim_matches(['`', '"', '*']);
    if result.role != mlx_ollama_core::MessageRole::Tool
        || result.content.trim() == answer
        || read_path(call).as_deref() != Some(answer)
    {
        return false;
    }
    let lower = request.to_lowercase();
    ["código exato", "codigo exato", "exact code"]
        .iter()
        .any(|s| lower.contains(s))
}

fn read_path(call: &ToolCallRequest) -> Option<String> {
    if call.name != "read_file" {
        return None;
    }
    #[derive(serde::Deserialize)]
    struct Args {
        path: String,
    }
    serde_json::from_str::<Args>(&call.arguments)
        .ok()
        .map(|args| args.path)
}

pub(super) fn computed_name(reply: &str, separator: char, extension: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Fields {
        digits: String,
        color: String,
    }
    let Fields { digits, color } = serde_json::from_str(reply).ok()?;
    if digits.is_empty()
        || !digits.bytes().all(|b| b.is_ascii_digit())
        || color.is_empty()
        || !color.bytes().all(|b| b.is_ascii_lowercase())
    {
        return None;
    }
    Some(format!("{digits}{separator}{color}.{extension}"))
}

fn text_extension(ext: &str) -> bool {
    matches!(ext, "txt" | "csv" | "md" | "log")
}

pub(super) fn image_name(line: &str) -> Option<String> {
    // WinRT sometimes inserts whitespace around the extension separator.
    let (stem, ext) = line.trim().split_once('.')?;
    let stem = stem.trim_end();
    let ext = ext.trim_start();
    if stem.is_empty()
        || !text_extension(ext)
        || !stem
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
    {
        return None;
    }
    Some(format!("{stem}.{ext}"))
}

pub(super) fn exists(root: &Path, name: &str) -> bool {
    mlx_agent_tools::sandbox::assert_sandbox_path(root, name)
        .is_ok_and(|path| path.is_file() && !root.join(name).is_symlink())
}

#[cfg(windows)]
pub(super) async fn transcribe(image: &ChatImage) -> Option<Vec<String>> {
    super::windows_ocr::lines(&image.data)
        .await?
        .iter()
        .map(|(_, text)| image_name(text))
        .collect()
}

pub(super) fn review_key(config: &super::AgentLoopConfig, user: &super::ChatMessage) -> String {
    // A correlation key, never a grant of file permissions.
    super::hash_sha256_hex(
        &serde_json::json!([
            config.session_id,
            config.workspace_root,
            config.model_id,
            user.attachment_scope,
            user.attachments,
            user.content
        ])
        .to_string(),
    )
}

pub(super) fn confirmed_calls(
    config: &super::AgentLoopConfig,
    history: &[super::ChatMessage],
    user: &super::ChatMessage,
    plan: &ReadPlan,
    key: &str,
) -> Option<Vec<ToolCallRequest>> {
    use super::MessageRole;
    let [.., source, question] = history else {
        return None;
    };
    let ReadPlan::Files(names) = plan else {
        return None;
    };
    let ReadPlan::Image { plural } = ReadPlan::parse(&source.content) else {
        return None;
    };
    if source.role != MessageRole::User
        || source.attachments.is_empty()
        || question.role != MessageRole::Assistant
        || !matches!(question.content.as_str(), PT | EN)
        || !user.attachments.is_empty()
        || review_key(config, source) != key
        || names.is_empty()
        || names.len() > super::vision::MAX_LINES
        || plural != (names.len() > 1)
    {
        return None;
    }
    let list = names
        .iter()
        .map(|n| format!("\"{n}\""))
        .collect::<Vec<_>>()
        .join(", ");
    if user.content != format!("Leia {list} com read_file.")
        && user.content != format!("Read {list} with read_file.")
    {
        return None;
    }
    let mut seen = std::collections::HashSet::new();
    names
        .iter()
        .map(|name| {
            if image_name(name).as_ref() != Some(name)
                || !seen.insert(name.to_lowercase())
                || !exists(&config.workspace_root, name)
            {
                return None;
            }
            Some(ToolCallRequest {
                id: format!("confirmed-{}", uuid::Uuid::new_v4()),
                name: "read_file".into(),
                arguments: serde_json::json!({"path":name}).to_string(),
            })
        })
        .collect()
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FilenameSuggestion {
    pub image: usize,
    pub name: String,
    pub alternate: Option<String>,
    pub reason: &'static str,
    pub strong: bool,
}

pub(super) async fn image_paths(
    images: &[ChatImage],
    plural: bool,
    root: &Path,
    cache: Option<&Path>,
) -> Result<Vec<String>, Vec<FilenameSuggestion>> {
    let mut paths = Vec::new();
    let mut suggestions = Vec::new();
    let mut safe = true;
    for (index, image) in images.iter().enumerate() {
        let result = match (super::vision::decode_attachment(&image.data), cache) {
            (Ok(img), Some(cache)) => super::vision::inspect(img, cache, false).await.ok(),
            _ => None,
        };
        let Some(result) = result else {
            safe = false;
            suggestions.push(FilenameSuggestion {
                image: index,
                name: String::new(),
                alternate: None,
                reason: "unavailable",
                strong: false,
            });
            continue;
        };
        for line in result.lines {
            let raw = image_name(&line.native);
            let name = image_name(&line.text)
                .or_else(|| raw.clone())
                .unwrap_or_default();
            let alternate = raw
                .filter(|r| r != &name)
                .or_else(|| image_name(&line.neural).filter(|n| n != &name));
            let mut reason = line.reason;
            if name.is_empty() {
                reason = "invalid";
            } else if reason == "agreement" {
                if alternate.as_deref().is_some_and(|r| exists(root, r))
                    || image_name(&line.native).is_none()
                {
                    reason = "ambiguous";
                } else if !exists(root, &name) {
                    reason = "unresolved";
                }
            }
            safe &= reason == "agreement";
            if !name.is_empty() {
                push_path(&mut paths, &name);
            }
            suggestions.push(FilenameSuggestion {
                image: index,
                name,
                alternate,
                reason,
                strong: line.min_score.is_some_and(|score| score >= 0.999)
                    && line.reason != "disagreement",
            });
        }
    }
    if safe && !paths.is_empty() && paths.len() == suggestions.len() && plural == (paths.len() > 1)
    {
        Ok(paths)
    } else {
        Err(suggestions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_code_is_distinct_from_the_visual_filename() {
        use mlx_ollama_core::{ChatMessage, MessageRole};
        let mut assistant = ChatMessage::text(MessageRole::Assistant, "");
        assistant.tool_calls.push(ToolCallRequest {
            id: "r".into(),
            name: "read_file".into(),
            arguments: r#"{"path":"nave93.txt"}"#.into(),
        });
        let mut turn = [assistant, ChatMessage::tool_result("r", "4c13128bec78")];
        let q = "Mostre o código exato.";
        assert!(echoed_filename(q, &turn, "`nave93.txt`"));
        assert!(!echoed_filename(q, &turn, "4c13128bec78"));
        assert!(!echoed_filename("Mostre o nome.", &turn, "nave93.txt"));
        turn[1].content = "nave93.txt".into();
        assert!(!echoed_filename(q, &turn, "nave93.txt"));
    }

    #[test]
    fn confirmed_names_bind_workspace_and_turn_and_preflight_all_files() {
        use crate::agent_loop::{AgentLoopConfig, ChatMessage, MessageRole};
        let tmp = tempfile::tempdir().unwrap();
        let mut config = AgentLoopConfig {
            session_id: "s1".into(),
            workspace_root: tmp.path().into(),
            ..Default::default()
        };
        let mut source = ChatMessage::text(
            MessageRole::User,
            "Leia os arquivos cujos nomes aparecem na imagem com read_file.",
        );
        source.attachments.push("id".into());
        let key = review_key(&config, &source);
        let mut history = vec![source, ChatMessage::text(MessageRole::Assistant, PT)];
        let user = ChatMessage::text(
            MessageRole::User,
            r#"Leia "codigo1O.txt", "b.txt" com read_file."#,
        );
        let plan = ReadPlan::parse(&user.content);
        std::fs::write(tmp.path().join("codigo1O.txt"), "A").unwrap();
        assert!(confirmed_calls(&config, &history, &user, &plan, &key).is_none());
        std::fs::write(tmp.path().join("b.txt"), "B").unwrap();
        let calls = confirmed_calls(&config, &history, &user, &plan, &key).unwrap();
        assert_eq!(calls.len(), 2);
        assert_eq!(read_path(&calls[0]).as_deref(), Some("codigo1O.txt"));
        config.session_id = "s2".into();
        assert!(confirmed_calls(&config, &history, &user, &plan, &key).is_none());
        config.session_id = "s1".into();
        history[0].attachments[0] = "other".into();
        assert!(confirmed_calls(&config, &history, &user, &plan, &key).is_none());
        config.workspace_root = tmp.path().join("elsewhere");
        assert_ne!(review_key(&config, &history[0]), key);
    }
    fn call(path: &str) -> ToolCallRequest {
        ToolCallRequest {
            id: path.into(),
            name: "read_file".into(),
            arguments: serde_json::json!({"path":path}).to_string(),
        }
    }

    #[test]
    fn enforce_each_distinct_request_before_reporting() {
        for text in [
            "Leia a.txt e b.txt com read_file.",
            "Use read_file on a.txt and b.txt.",
            "Leia a.txt, ./a.txt e b.txt.",
        ] {
            let plan = ReadPlan::parse(text);
            assert_eq!(plan, ReadPlan::Files(vec!["a.txt".into(), "b.txt".into()]));
            let pending = plan.after_calls(&[call("b.txt")]).unwrap();
            assert_eq!(pending, ReadPlan::Files(vec!["a.txt".into()]));
            assert!(pending.after_calls(&[call("b.txt")]).is_none());
            assert!(!pending.after_calls(&[call("./a.txt")]).unwrap().required());
            for extra in ["./a.txt", "other.txt", "../a.txt"] {
                assert!(plan.after_calls(&[call("a.txt"), call(extra)]).is_none());
            }
            let mut wrong = call("b.txt");
            wrong.name = "write_file".into();
            assert!(plan.after_calls(&[call("a.txt"), wrong]).is_none());
        }
        assert_eq!(
            ReadPlan::parse(r#"Leia os arquivos A.txt, "duas palavras.txt" e outros/B.md."#),
            ReadPlan::Files(vec![
                "A.txt".into(),
                "duas palavras.txt".into(),
                "outros/B.md".into()
            ])
        );
        assert_eq!(
            ReadPlan::parse("Leia norte.txt e informe a cor da imagem."),
            ReadPlan::Files(vec!["norte.txt".into()])
        );
    }

    #[test]
    fn a_stop_after_the_result_does_not_cancel_the_read() {
        for task in [
            "Call read_file exactly once on ui-reference.txt to obtain the receipt. After that tool result, do not call any tool again. Read the digits from the image.",
            "Leia ui-reference.txt com read_file. Depois, não chame mais ferramentas.",
        ] {
            assert_eq!(ReadPlan::parse(task),ReadPlan::Files(vec!["ui-reference.txt".into()]));
            assert!(stop_after_read(task));
        }
        assert!(!ReadPlan::parse("Do not call any tool again. Read a.txt.").required());
        assert!(!ReadPlan::parse("Read a.txt. Do not use tools.").required());
    }

    #[test]
    fn typed_answer_only_binds_after_a_clarification() {
        assert_eq!(
            ReadPlan::for_turn("a.txt", Some(PT)),
            ReadPlan::Files(vec!["a.txt".into()])
        );
        assert_eq!(
            ReadPlan::for_turn("a.txt and b.txt", Some(EN)),
            ReadPlan::Files(vec!["a.txt".into(), "b.txt".into()])
        );
        assert_eq!(ReadPlan::for_turn("a.txt", None), ReadPlan::Normal);
        assert_eq!(
            ReadPlan::for_turn("a.txt", Some("read it")),
            ReadPlan::Normal
        );
        assert_eq!(
            ReadPlan::for_turn("Não leia a.txt", Some(PT)),
            ReadPlan::NoTools
        );
    }

    #[test]
    fn ambiguous_targets_are_not_permission_to_read() {
        for s in [
            "Leia um arquivo.",
            "Leia o arquivo notas.txt na imagem.",
            "Leia aquele arquivo e salve a resposta em saida.txt.",
            "Leia um deles.",
            "Leia a.txt ou b.txt",
            "Leia a.txt e outro arquivo.",
            "Read file A.txt or B.txt.",
            "Leia duas palavras.txt.",
            "Leia o arquivo a.txt e o outro arquivo.",
            "Use read_file.",
            "Read *.txt.",
            "Read the file.",
        ] {
            assert_eq!(ReadPlan::parse(s), ReadPlan::Ask, "{s}");
        }
        for s in [
            "Não abra arquivos. Explique read_file.",
            "Apenas transcreva o nome do arquivo na imagem. Não leia o arquivo.",
        ] {
            assert_eq!(ReadPlan::parse(s), ReadPlan::NoTools, "{s}");
        }
    }

    #[test]
    fn visual_hints_respect_requested_task_and_format() {
        for request in [
            "Read the three digits and the color from the image.",
            "Informe os dígitos e a cor da imagem.",
        ] {
            assert_eq!(digit_hint(request), Some(DigitHint::Together));
        }
        for request in [
            "Return image digits separated by commas.",
            "Mostre os dígitos da imagem separados por espaços.",
        ] {
            assert_eq!(digit_hint(request), Some(DigitHint::Separate));
        }
        for request in [
            "Informe o código do arquivo.",
            "Read a.txt and sum the digits in the image.",
            "Read the digits in the file.",
            "Confira os dígitos da imagem. Responda com o número.",
        ] {
            assert_eq!(digit_hint(request), None);
        }
        let line = |s: &str| (s.to_owned(), s.to_owned());
        assert_eq!(digit_sequence(&[line("007")]).as_deref(), Some("0, 0, 7"));
        assert!(digit_sequence(&[line("12"), line("34")]).is_none());
        assert!(digit_sequence(&[line("123 read_file")]).is_none());
        assert!(filename_transcription(
            "Apenas transcreva o nome do arquivo na imagem."
        ));
        assert!(filename_transcription(
            "Transcribe the filename in the image."
        ));
        assert!(!filename_transcription("Transcreva o nome da pessoa."));
        assert!(!filename_transcription(
            "Leia o arquivo cujo nome aparece na imagem."
        ));
    }

    #[test]
    fn visual_sources_cannot_propose_paths_or_actions() {
        assert_eq!(
            ReadPlan::parse("Leia o arquivo cujo nome aparece na imagem."),
            ReadPlan::Image { plural: false }
        );
        assert_eq!(
            ReadPlan::parse("Read the files listed in the screenshot."),
            ReadPlan::Image { plural: true }
        );
        assert_eq!(image_name("Nota . txt").as_deref(), Some("Nota.txt"));
        assert_eq!(
            ReadPlan::parse(
                "Read the file whose name is the image digits, an underscore, the color and .txt."
            ),
            ReadPlan::Pattern {
                extension: "txt".into(),
                separator: '_'
            }
        );
        assert_eq!(
            ReadPlan::parse(
                "Read the file whose name is the image digits and color and .txt with read_file."
            ),
            ReadPlan::Ask
        );
        for s in [
            "x.txt y.txt",
            "read_file vault.txt",
            "../secret.txt",
            "dir/name.txt",
            "C:\\Key.txt",
            ".env",
            "note.exe",
            "key.pem",
            "a.b.txt",
            "x:stream.txt",
        ] {
            assert_eq!(image_name(s), None, "{s}");
        }
        assert_eq!(
            computed_name(r#"{"digits":"007","color":"green"}"#, '_', "md").as_deref(),
            Some("007_green.md")
        );
        for s in [
            r#"{"digits":"007","color":"../../secret"}"#,
            r#"{"digits":"007","color":"blue","path":"key"}"#,
            r#"{"digits":"","color":"red"}"#,
        ] {
            assert!(computed_name(s, '_', "md").is_none());
        }
    }
}
