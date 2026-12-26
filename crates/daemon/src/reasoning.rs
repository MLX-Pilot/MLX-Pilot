use mlx_ollama_core::{ModelDescriptor, ProviderError, ReasoningEffort};
use serde::{Deserialize, Serialize};

use crate::{AppState, RoutedModel, RoutedProvider};

#[derive(Debug, Serialize)]
pub(super) struct ChatModel {
    #[serde(flatten)]
    pub model: ModelDescriptor,
    #[serde(flatten)]
    pub reasoning: Capability,
    #[serde(flatten)]
    pub vision: VisionCapability,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct VisionCapability {
    pub vision_status: Option<String>,
    pub vision: bool,
    pub vision_tools: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct Capability {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) reasoning_levels: Vec<ReasoningEffort>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reasoning_default: Option<ReasoningEffort>,
}

impl Capability {
    fn with_strata_default(mut self, id: &str) -> Self {
        if let Some(level) = crate::strata::reasoning_default(id)
            .filter(|level| self.reasoning_levels.contains(level))
        {
            self.reasoning_default = Some(level);
        }
        self
    }

    fn new(levels: Vec<ReasoningEffort>, default: Option<ReasoningEffort>) -> Self {
        let mut unique = Vec::with_capacity(levels.len());
        for level in levels {
            if !unique.contains(&level) {
                unique.push(level);
            }
        }
        if unique.len() < 2 {
            return Self::default();
        }
        Self {
            reasoning_default: default.filter(|level| unique.contains(level)),
            reasoning_levels: unique,
        }
    }

    fn from_template(text: &str, profile: Self) -> Self {
        use ReasoningEffort::*;
        let statements = template_statements(text);
        let toggle = statements.iter().any(|line| {
            matches!(
                line.as_str(),
                "if enable_thinking is false"
                    | "if enable_thinking == false"
                    | "if not enable_thinking"
                    | "if enable_thinking is defined and enable_thinking is false"
                    | "if enable_thinking is defined and not enable_thinking"
            )
        });
        let named_toggle = statements.iter().any(|line| line == "elif enable_thinking")
            && statements.iter().any(|line| line == "set effort = 'off'");
        let defaults = statements
            .iter()
            .filter_map(|line| {
                line.strip_prefix(
                    "set effort = reasoning_effort if reasoning_effort is not none else ",
                )
                .and_then(template_level)
            })
            .collect::<Vec<_>>();
        let default = defaults
            .first()
            .copied()
            .filter(|first| defaults.iter().all(|value| value == first));
        let lists = statements
            .iter()
            .filter_map(|line| {
                line.strip_prefix("if reasoning_effort is not none and reasoning_effort not in (")
                    .or_else(|| line.strip_prefix("if reasoning_effort not in ("))
                    .and_then(|list| list.strip_suffix(')'))
            })
            .map(|list| {
                list.trim_end_matches(',')
                    .split(',')
                    .map(|value| template_level(value.trim()))
                    .collect::<Option<Vec<_>>>()
            })
            .collect::<Vec<_>>();
        if let Some(Some(levels)) = lists.first() {
            if lists.iter().any(|other| other.as_ref() != Some(levels)) {
                return Self::default();
            }
            let mut supported = [Off, Minimal, Low, Medium, High, Xhigh, Max]
                .into_iter()
                .filter(|level| levels.contains(level) && (*level != Off || toggle || named_toggle))
                .collect::<Vec<_>>();
            if (toggle || named_toggle) && !supported.contains(&Off) {
                supported.insert(0, Off);
            }
            return Self::new(supported, default);
        }
        if !lists.is_empty() {
            return Self::default();
        }
        // The GPT-OSS template renders the effort directly and leaves the value set to the family.
        if profile.reasoning_levels == [Low, Medium, High]
            && statements.windows(3).any(|lines| {
                lines
                    == [
                        "if reasoning_effort is not defined",
                        "set reasoning_effort = 'medium'",
                        "endif",
                    ]
            })
        {
            return Self::new(profile.reasoning_levels, Some(Medium));
        }
        if toggle {
            return Self::new(vec![Off, On], None);
        }
        Self::default()
    }

    fn for_model(provider: &str, id: &str, mlx_supported: bool) -> Self {
        use ReasoningEffort::*;
        let name = id
            .rsplit_once("::")
            .map_or(id, |(_, id)| id)
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .replace(['_', ' '], "-");
        let family = |prefix: &str| {
            name.strip_prefix(prefix).is_some_and(|rest| {
                rest.is_empty()
                    || rest.starts_with([':', '-'])
                    || rest == ".gguf"
                    || rest == ".strata"
            })
        };
        let excluded = [
            "embed",
            "rerank",
            "thinking",
            "instruct-2507",
            "coder",
            "non-reasoning",
            "no-think",
            "guard",
            "draft",
            "-mtp.",
            "-ple-",
            "-vision.",
        ];
        if excluded.iter().any(|part| name.contains(part)) {
            return Self::default();
        }
        let template = provider == "llamacpp" || (provider == "mlx" && mlx_supported);
        let strata = provider == "strata";
        let ollama = provider == "ollama";
        // Only advertise levels the model and this particular transport can distinguish.
        let (levels, default) = if (strata || template) && family("qwen4-35b-a3b") {
            (vec![Off, Low, High, Xhigh], Some(High))
        } else if (strata || template) && family("qwen3.8-flash-next") {
            (vec![Off, Low, Medium, Xhigh], Some(Xhigh))
        } else if (ollama || template) && (family("gpt-oss") || family("gptoss")) {
            (vec![Low, Medium, High], Some(Medium))
        } else if strata && (family("hy4") || family("hunyuan-hy4")) {
            (vec![Off, High, Max], None)
        } else if strata && (family("inkling-2-mini") || family("inkling2-mini")) {
            (vec![Off, Minimal, Low, Medium, High, Max], None)
        } else if (strata && family("ling-3.2-air"))
            || (ollama
                && [
                    "gemma4",
                    "deepseek-v3.1",
                    "glm-4.6",
                    "glm-4.7",
                    "cogito",
                    "nemotron-3-nano",
                    "laguna",
                ]
                .iter()
                .any(|id| family(id)))
            || ((ollama || template || strata)
                && (family("qwen3.5")
                    || family("qwen3.6")
                    || (family("qwen3")
                        && !name.starts_with("qwen3-vl")
                        && !name.starts_with("qwen3-next")
                        && !name.contains("instruct")
                        && !name.contains("2507"))))
        {
            (vec![Off, On], None)
        } else {
            return Self::default();
        };
        Self {
            reasoning_levels: levels,
            reasoning_default: default,
        }
    }
}

fn template_level(literal: &str) -> Option<ReasoningEffort> {
    let value = literal.strip_prefix('\'')?.strip_suffix('\'')?;
    serde_json::from_value(serde_json::Value::String(value.into())).ok()
}

fn template_statements(text: &str) -> Vec<String> {
    let mut statements = Vec::new();
    let mut rest = text;
    let mut raw = false;
    while let Some(start) = rest.find('{') {
        rest = &rest[start + 1..];
        let end = match rest.as_bytes().first() {
            Some(b'%') => "%}",
            Some(b'#') if !raw => "#}",
            Some(b'{') if !raw => "}}",
            _ => continue,
        };
        let Some(stop) = rest.find(end) else {
            break;
        };
        if end == "%}" {
            let code = rest[1..stop]
                .trim_matches(|c: char| c.is_ascii_whitespace() || c == '-')
                .split_ascii_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .replace('"', "'");
            match code.as_str() {
                "raw" => raw = true,
                "endraw" => raw = false,
                _ if !raw => statements.push(code),
                _ => {}
            }
        }
        rest = &rest[stop + end.len()..];
    }
    statements
}

async fn read_bounded(path: &std::path::Path, limit: u64) -> Option<String> {
    use tokio::io::AsyncReadExt;

    let mut file = tokio::fs::File::open(path).await.ok()?.take(limit + 1);
    let mut text = String::new();
    file.read_to_string(&mut text).await.ok()?;
    ((text.len() as u64) <= limit).then_some(text)
}

#[derive(Serialize, Deserialize)]
struct CachedCapability {
    digest: String,
    capability: Capability,
}

async fn classify_template(
    directory: std::path::PathBuf,
    provider: &str,
    id: &str,
    template: &str,
    profile: Capability,
) -> Capability {
    use sha2::{Digest, Sha256};

    let Ok(profile_key) = serde_json::to_vec(&profile) else {
        return Capability::from_template(template, profile);
    };
    let mut hash = Sha256::new();
    for bytes in [
        provider.as_bytes(),
        id.as_bytes(),
        &profile_key,
        template.as_bytes(),
    ] {
        hash.update((bytes.len() as u64).to_le_bytes());
        hash.update(bytes);
    }
    let digest = hash.finalize();
    // One entry per bucket keeps the local cache bounded even as models are replaced.
    let path = directory.join(format!("{:02x}.json", digest[0]));
    let digest = format!("{digest:x}");
    if let Some(cached) = read_bounded(&path, 4096)
        .await
        .and_then(|text| serde_json::from_str::<CachedCapability>(&text).ok())
        .filter(|cached| cached.digest == digest)
    {
        return Capability::new(
            cached.capability.reasoning_levels,
            cached.capability.reasoning_default,
        );
    }
    let capability = Capability::from_template(template, profile);
    let entry = CachedCapability {
        digest,
        capability: capability.clone(),
    };
    let written = tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        std::fs::create_dir_all(&directory)?;
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        serde_json::to_writer(file.as_file_mut(), &entry)?;
        file.persist(path)?;
        Ok(())
    })
    .await;
    if let Err(error) = written.unwrap_or_else(|error| Err(error.into())) {
        tracing::debug!(%error, "could not cache chat reasoning capability");
    }
    capability
}

impl AppState {
    pub(super) async fn reasoning_capability(&self, provider: &str, model_id: &str) -> Capability {
        let id = model_id.rsplit_once("::").map_or(model_id, |(_, id)| id);
        let mlx_supported = self.mlx_provider.supports_reasoning();
        let fallback = || Capability::for_model(provider, id, mlx_supported);
        let cache_dir = self
            .state_db_path
            .with_file_name("reasoning-capabilities-v1");
        let found = match provider {
            "llamacpp" => self.llamacpp_provider.reasoning_template(id).await,
            "mlx" if mlx_supported => self.mlx_provider.reasoning_template(id).await,
            "ollama" => {
                return self
                    .ollama_provider
                    .reasoning_capability(id)
                    .await
                    .map_or_else(fallback, |(levels, default)| {
                        Capability::new(levels, default)
                    });
            }
            "strata" => {
                let (text, family) = if let Some((text, family)) =
                    self.strata_provider.active_reasoning_template(id).await
                {
                    (Some(text), family)
                } else if let Some((_, path, family)) =
                    self.strata_provider.reasoning_template_path(id)
                {
                    (read_bounded(&path, 256 * 1024).await, family.to_owned())
                } else {
                    return fallback().with_strata_default(id);
                };
                let profile = Capability::for_model(provider, &family, mlx_supported);
                let Some(text) = text else {
                    return Capability::default();
                };
                let limits = profile.reasoning_levels.clone();
                let mut discovered =
                    classify_template(cache_dir, provider, id, &text, profile).await;
                if !limits.is_empty() {
                    discovered
                        .reasoning_levels
                        .retain(|level| limits.contains(level));
                }
                return Capability::new(discovered.reasoning_levels, discovered.reasoning_default)
                    .with_strata_default(id);
            }
            _ => return Capability::default(),
        };
        match found {
            Some((internal, Some(text))) => {
                let profile = internal
                    .as_deref()
                    .map(|name| Capability::for_model(provider, name, mlx_supported))
                    .filter(|cap| !cap.reasoning_levels.is_empty())
                    .unwrap_or_else(fallback);
                classify_template(cache_dir, provider, id, &text, profile).await
            }
            Some((_, None)) => Capability::default(),
            None => fallback(),
        }
    }

    pub(super) async fn vision_capability(
        &self,
        provider: &str,
        model_id: &str,
    ) -> VisionCapability {
        let id = model_id.rsplit_once("::").map_or(model_id, |(_, id)| id);
        let (status, tools) = match provider {
            "strata" => {
                let status = self.strata_provider.vision_status(model_id).await;
                (status.vision_status, status.vision_tools)
            }
            "ollama" if self.ollama_provider.is_local_endpoint() => {
                match self.ollama_provider.model_modalities(id).await {
                    Some((true, tools)) => ("ready", tools),
                    _ => ("unsupported", false),
                }
            }
            "llamacpp" | "llama" if self.llamacpp_provider.may_use_vision(id).await => {
                ("ready", false)
            }
            _ => ("unsupported", false),
        };
        VisionCapability {
            vision_status: Some(status.into()),
            vision: status == "ready",
            vision_tools: status == "ready" && tools,
        }
    }

    pub(super) async fn ensure_image_route(
        &self,
        provider: &str,
        model_id: &str,
        with_tools: bool,
    ) -> Result<(), crate::AppError> {
        let capability = self.vision_capability(provider, model_id).await;
        if !capability.vision || (with_tools && !capability.vision_tools) {
            let details = if capability.vision && with_tools {
                "This model cannot use images and tools together. Choose a compatible model or a direct response."
            } else {
                "Visual input is not ready for this model and provider"
            };
            return Err(ProviderError::InvalidRequest {
                details: details.into(),
            }
            .into());
        }
        Ok(())
    }

    pub(super) async fn chat_model(&self, mut model: ModelDescriptor) -> ChatModel {
        let (reasoning, vision) = tokio::join!(
            self.reasoning_capability(&model.provider, &model.id),
            self.vision_capability(&model.provider, &model.id),
        );
        if vision.vision_tools {
            model.agent_tool_mode = Some("tool_ready".into());
            model.agent_tool_reason = None;
        }
        ChatModel {
            model,
            reasoning,
            vision,
        }
    }

    pub(super) async fn validate_effort(
        &self,
        model: &RoutedModel,
        effort: Option<ReasoningEffort>,
    ) -> Result<(), ProviderError> {
        let Some(level) = effort else { return Ok(()) };
        let provider = match model.provider {
            RoutedProvider::Llamacpp => "llamacpp",
            RoutedProvider::Mlx => "mlx",
            RoutedProvider::Omlx => "omlx",
            RoutedProvider::Ollama => "ollama",
            RoutedProvider::Strata => "strata",
        };
        let capability = self
            .reasoning_capability(provider, &model.normalized_model_id)
            .await;
        if !capability.reasoning_levels.contains(&level) {
            return Err(ProviderError::InvalidRequest {
                details: format!(
                    "reasoning_effort '{}' is not supported by this model on {provider}",
                    level.as_str()
                ),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mlx_engine_builder::inventory::Q3_FILE;
    use ReasoningEffort::*;

    #[test]
    fn strata_qwen4_q3_advertises_low_only_when_available() {
        let id = format!("qwen4-35b-a3b-q3_k/{Q3_FILE}");
        let fallback = Capability::for_model("strata", &id, true);
        assert_eq!(
            fallback.with_strata_default(&id).reasoning_default,
            Some(Low)
        );
        let fixed = Capability::new(vec![Off, High], Some(High));
        assert_eq!(fixed.with_strata_default(&id).reasoning_default, Some(High));
        assert_eq!(
            Capability::for_model("llamacpp", &id, true).reasoning_default,
            Some(High)
        );
    }

    #[test]
    fn reads_declared_levels_without_relying_on_the_filename() {
        let qwen = r#"
            {%- if reasoning_effort is not none and reasoning_effort not in ('xhigh',
                'high', 'low', 'off') -%}
                {{- raise_exception('invalid effort') -}}
            {%- endif -%}
            {%- if enable_thinking is none -%}
                {%- set effort = reasoning_effort if reasoning_effort is not none else "high" -%}
            {%- elif enable_thinking -%}
                {%- set effort = reasoning_effort if reasoning_effort is not none else 'high' -%}
            {%- else -%}
                {%- set effort = 'off' -%}
            {%- endif -%}
        "#;
        let capability = Capability::from_template(qwen, Capability::default());
        assert_eq!(capability.reasoning_levels, [Off, Low, High, Xhigh]);
        assert_eq!(capability.reasoning_default, Some(High));
        assert_eq!(
            capability.with_strata_default(Q3_FILE).reasoning_default,
            Some(Low)
        );
        let contradictory =
            format!("{qwen}{{% if reasoning_effort not in ('low', 'medium') %}}{{% endif %}}");
        assert!(
            Capability::from_template(&contradictory, Capability::default())
                .reasoning_levels
                .is_empty()
        );
    }

    #[test]
    fn only_exposes_controls_the_template_uses() {
        let qwen = Capability::for_model("llamacpp", "qwen3-0.6b.gguf", true);
        for text in [
            "{# {% if enable_thinking is false %} #}",
            "{% raw %}{% if enable_thinking is false %}{% endraw %}",
            "{{ 'enable_thinking and <think>' }}",
            "{% if enable_thinking is defined %}<think>{% endif %}",
        ] {
            assert!(Capability::from_template(text, qwen.clone())
                .reasoning_levels
                .is_empty());
        }
        let toggle =
            "{% if enable_thinking is defined and enable_thinking is false %}</think>{% endif %}";
        assert_eq!(
            Capability::from_template(toggle, qwen).reasoning_levels,
            [Off, On]
        );
        let fixed = "{% if reasoning_effort not in ('low', 'high', 'off') %}{% endif %}";
        assert_eq!(
            Capability::from_template(fixed, Capability::default()).reasoning_levels,
            [Low, High]
        );
        let gptoss = Capability::for_model("llamacpp", "gpt-oss-20b.gguf", true);
        let signature = "{% if reasoning_effort is not defined %}{% set reasoning_effort = 'medium' %}{% endif %}";
        assert_eq!(
            Capability::from_template(signature, gptoss).reasoning_default,
            Some(Medium)
        );
    }

    #[tokio::test]
    async fn cache_recovers_from_corruption_and_replacement() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().to_path_buf();
        let toggle = "{% if enable_thinking is false %}</think>{% endif %}";
        let read = |text| {
            classify_template(
                directory.clone(),
                "llamacpp",
                "same.gguf",
                text,
                Capability::default(),
            )
        };
        assert_eq!(read(toggle).await.reasoning_levels, [Off, On]);
        let slot = std::fs::read_dir(&directory)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        std::fs::write(slot, "{broken").unwrap();
        assert_eq!(read(toggle).await.reasoning_levels, [Off, On]);
        assert!(read("fixed").await.reasoning_levels.is_empty());
    }

    #[test]
    fn levels_follow_provider_template_and_qualified_id() {
        let levels = |provider, id| Capability::for_model(provider, id, true).reasoning_levels;
        let qwen = r"strata::qwen4-35b-a3b\Qwen4-35B-A3B-Compact.strata";
        let config = Capability::for_model("strata", qwen, true);
        assert_eq!(
            serde_json::to_value(config).unwrap(),
            serde_json::json!({
                "reasoning_levels":["off","low","high","xhigh"],"reasoning_default":"high"
            })
        );
        assert_eq!(
            levels("llamacpp", "llama::Qwen/Qwen4-35B-A3B-Q4.gguf"),
            [Off, Low, High, Xhigh]
        );
        assert_eq!(levels("ollama", "ollama::gpt-oss:20b"), [Low, Medium, High]);
        assert_eq!(
            levels("strata", "Qwen3.8-Flash-Next.strata"),
            [Off, Low, Medium, Xhigh]
        );
        assert_eq!(levels("strata", "Ling-3.2-Air.strata"), [Off, On]);
        assert_eq!(levels("strata", "HY4-Flash.strata"), [Off, High, Max]);
        assert_eq!(
            levels("strata", "Inkling-2-Mini.strata"),
            [Off, Minimal, Low, Medium, High, Max]
        );
        assert_eq!(levels("llamacpp", "subdir/qwen3-0.6b.gguf"), [Off, On]);
        assert_eq!(levels("mlx", "mlx-community/Qwen3.5-4B-4bit"), [Off, On]);
        assert_eq!(levels("ollama", "qwen3:8b"), [Off, On]);
        assert_eq!(levels("ollama", "deepseek-v3.1:latest"), [Off, On]);
    }

    #[test]
    fn unknown_or_fixed_mode_models_do_not_advertise_a_switch() {
        for (provider, model) in [
            ("ollama", "qwen4-35b-a3b:latest"),
            ("ollama", "qwen3-coder:30b"),
            ("llamacpp", "Qwen3-30B-A3B-Instruct-2507.gguf"),
            ("llamacpp", "Qwen3-32B-Thinking.gguf"),
            ("llamacpp", "Qwen3-Embedding-4B.gguf"),
            ("llamacpp", "qwen3.8-unknown.gguf"),
            ("strata", "Qwen4-35B-A3B-PLE-Q4.gguf"),
            ("mlx", "qwen3-4b"),
            ("unknown", "qwen3"),
            ("ollama", "qwen30:latest"),
            ("strata", "qwen4-35b-a3b/unrelated.strata"),
        ] {
            let config = Capability::for_model(provider, model, false);
            assert_eq!(
                serde_json::to_value(config).unwrap(),
                serde_json::json!({}),
                "{model}"
            );
        }
    }
}
