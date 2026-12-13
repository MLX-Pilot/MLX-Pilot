use mlx_ollama_core::{ModelDescriptor, ProviderError, ReasoningEffort};
use serde::{Deserialize, Serialize};

use crate::{AppState, RoutedModel, RoutedProvider};

#[derive(Serialize)]
pub(super) struct ChatModel {
    #[serde(flatten)]
    pub model: ModelDescriptor,
    #[serde(flatten)]
    pub reasoning: Capability,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct Capability {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    reasoning_levels: Vec<ReasoningEffort>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reasoning_default: Option<ReasoningEffort>,
}

impl Capability {
    fn for_model(provider: &str, id: &str, mlx_supported: bool) -> Self {
        use ReasoningEffort::*;
        let name = id
            .rsplit_once("::")
            .map_or(id, |(_, id)| id)
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .replace('_', "-");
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

impl AppState {
    pub(super) fn chat_model(&self, model: ModelDescriptor) -> ChatModel {
        let reasoning = Capability::for_model(
            &model.provider,
            &model.id,
            self.mlx_provider.supports_reasoning(),
        );
        ChatModel { model, reasoning }
    }

    pub(super) fn validate_effort(
        &self,
        model: &RoutedModel,
        effort: Option<ReasoningEffort>,
    ) -> Result<(), ProviderError> {
        let Some(level) = effort else { return Ok(()) };
        let provider = match model.provider {
            RoutedProvider::Llamacpp => "llamacpp",
            RoutedProvider::Mlx => "mlx",
            RoutedProvider::Ollama => "ollama",
            RoutedProvider::Strata => "strata",
        };
        let capability = Capability::for_model(
            provider,
            &model.normalized_model_id,
            self.mlx_provider.supports_reasoning(),
        );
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
    use ReasoningEffort::*;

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
