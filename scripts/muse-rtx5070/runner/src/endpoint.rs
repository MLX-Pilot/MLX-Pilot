use super::Job;
use anyhow::{ensure, Context, Result};
use reqwest::{Client, RequestBuilder};
use serde_json::{json, Value};
use std::env;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Endpoint<'a> {
    Muse(&'a str),
    MuseOmlx,
    Strata(&'static str),
    StrataLocal(&'static str),
    QwenLlama(bool),
    QwenOmlx(&'static str),
}

impl<'a> Endpoint<'a> {
    pub fn parse(mode: &'a str) -> Result<Self> {
        Ok(match mode {
            "qwen" => Self::Strata("off"),
            "qwen-low" => Self::Strata("low"),
            "qwen-high" => Self::Strata("high"),
            "qwen-xhigh" => Self::Strata("xhigh"),
            "qwen-local" => Self::StrataLocal("off"),
            "qwen-local-low" => Self::StrataLocal("low"),
            "qwen-llama" | "qwen-llama-low" => Self::QwenLlama(mode == "qwen-llama-low"),
            "qwen-omlx" => Self::QwenOmlx("off"),
            "qwen-omlx-low" => Self::QwenOmlx("low"),
            "qwen-omlx-high" => Self::QwenOmlx("high"),
            "muse-omlx-low" => Self::MuseOmlx,
            other if other.to_ascii_lowercase().starts_with("qwen") => {
                anyhow::bail!("unknown Qwen effort")
            }
            effort => Self::Muse(effort),
        })
    }

    pub fn model(self) -> &'static str {
        match self {
            Self::Muse(_) => "muse",
            Self::MuseOmlx => "Muse-Glimmer-1.5-30B",
            Self::Strata(_) | Self::StrataLocal(_) => "qwen4-35b-a3b-gsq-rco-q3_k",
            Self::QwenLlama(_) => "qwen",
            Self::QwenOmlx(_) => "Qwen4-35B-A3B-3bit-text",
        }
    }

    pub fn accepts_model(self, id: &str) -> bool {
        self.model() == id
            || (matches!(
                self,
                Self::Strata(_) | Self::StrataLocal(_) | Self::QwenLlama(_) | Self::QwenOmlx(_)
            ) && (1..=128).contains(&id.len())
                && id.as_bytes()[0].is_ascii_alphanumeric()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b)))
    }

    pub fn llama(self) -> bool {
        matches!(self, Self::Muse(_) | Self::QwenLlama(_))
    }

    pub fn request(
        self,
        client: &Client,
        port: u16,
        job: &Job,
        model: &str,
        until_stop: bool,
    ) -> Result<RequestBuilder> {
        let payload = self.request_body(job, model, until_stop)?;
        let mut req = client.post(format!("http://127.0.0.1:{port}/v1/chat/completions"));
        match self {
            Self::Strata(_) => req = req.bearer_auth(env::var("STRATA_API_KEY")?),
            Self::MuseOmlx | Self::QwenOmlx(_) => req = req.header("X-oMLX-Cache", "off"),
            _ => {}
        }
        Ok(req.json(&payload))
    }

    pub fn request_body(self, job: &Job, model: &str, until_stop: bool) -> Result<Value> {
        ensure!(self.accepts_model(model), "invalid model ID");
        ensure!(
            !until_stop || matches!(self, Self::Strata(_)),
            "--until-stop requires Qwen on authenticated Strata"
        );
        let (_, prompt, n) = job;
        let mut payload = json!({
            "model": model,
            "messages": [{"role": "user", "content": prompt}],
            "max_tokens": n, "stream": true, "stream_options": {"include_usage": true},
            "temperature": 0.0,
        });
        if until_stop {
            payload["max_tokens"] = json!(-1);
            payload["reasoning_budget_tokens"] = json!(0);
        }
        if self.llama() {
            payload["cache_prompt"] = json!(false);
        }
        if !matches!(self, Self::Strata(_) | Self::StrataLocal(_)) {
            payload["seed"] = json!(42);
        }
        match self {
            Self::Muse(effort) => payload["reasoning_effort"] = json!(effort),
            Self::MuseOmlx => {
                payload["chat_template_kwargs"] =
                    json!({"enable_thinking":true,"reasoning_effort":"low"});
            }
            Self::Strata(effort) | Self::StrataLocal(effort) => {
                payload["reasoning_effort"] = json!(effort);
                if effort == "off" {
                    payload["chat_template_kwargs"] = json!({"enable_thinking": false});
                }
            }
            Self::QwenOmlx(effort) => {
                payload["chat_template_kwargs"] =
                    json!({"enable_thinking": effort != "off", "reasoning_effort": effort});
            }
            Self::QwenLlama(low) => {
                let effort = if low { "low" } else { "off" };
                payload["chat_template_kwargs"] =
                    json!({"enable_thinking": low, "reasoning_effort": effort});
                payload["reasoning_effort"] = json!(effort);
            }
        }
        Ok(payload)
    }
}

// Re-encoding displayed content is not equivalent to counting generated token IDs.
// Keep this optional llama.cpp request out of the timed chat completion.
pub async fn retokenize(client: &Client, port: u16, answer: &str) -> Result<usize> {
    let reply = client
        .post(format!("http://127.0.0.1:{port}/tokenize"))
        .json(&json!({"content":answer,"add_special":false,"parse_special":false}))
        .send()
        .await?;
    ensure!(reply.status().is_success(), "HTTP {}", reply.status());
    let body: Value = reply.json().await?;
    let ids = body["tokens"].as_array().context("Missing tokens")?;
    ensure!(ids.iter().all(Value::is_u64), "Invalid token IDs");
    Ok(ids.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_effort_is_confined_to_omlx_chat_template() -> Result<()> {
        let client = Client::builder().no_proxy().build()?;
        let endpoint = Endpoint::parse("qwen-omlx-high")?;
        assert_eq!(endpoint.model(), "Qwen4-35B-A3B-3bit-text");
        for plan in ["q53", "q53-room", "q53-wide"] {
            for job in crate::plan(plan)? {
                let req = endpoint
                    .request(&client, 18088, &job, endpoint.model(), false)?
                    .build()?;
                assert_eq!(
                    req.url().as_str(),
                    "http://127.0.0.1:18088/v1/chat/completions"
                );
                assert!(!req.headers().contains_key("Authorization"));
                assert_eq!(req.headers()["X-oMLX-Cache"], "off");
                let body: Value = serde_json::from_slice(req.body().unwrap().as_bytes().unwrap())?;
                assert_eq!(
                    body,
                    json!({
                        "model": endpoint.model(),
                        "messages": [{"role":"user","content":job.1}],
                        "temperature":0.0, "seed":42, "max_tokens":job.2,
                        "stream":true, "stream_options":{"include_usage":true},
                        "chat_template_kwargs":{"enable_thinking":true,"reasoning_effort":"high"}
                    })
                );
            }
        }
        Ok(())
    }

    #[test]
    fn strata_local_uses_control_payload_without_auth() -> Result<()> {
        let client = Client::builder().no_proxy().build()?;
        for (mode, low) in [("qwen-local", false), ("qwen-local-low", true)] {
            let endpoint = Endpoint::parse(mode)?;
            assert_eq!(
                endpoint,
                Endpoint::StrataLocal(if low { "low" } else { "off" })
            );
            assert!(!endpoint.llama());
            assert_eq!(endpoint.model(), "qwen4-35b-a3b-gsq-rco-q3_k");
            for model in [endpoint.model(), "qwen4-35b-a3b-gsq-rco-q3_k_xxs"] {
                let req = endpoint
                    .request(
                        &client,
                        19090,
                        &("id".into(), "Teste".into(), 64),
                        model,
                        false,
                    )?
                    .build()?;
                assert_eq!(
                    req.url().as_str(),
                    "http://127.0.0.1:19090/v1/chat/completions"
                );
                assert!(!req.headers().contains_key("Authorization"));
                let data: Value = serde_json::from_slice(req.body().unwrap().as_bytes().unwrap())?;
                let mut expected = json!({
                    "model": model,
                    "messages": [{"role": "user", "content": "Teste"}],
                    "max_tokens": 64, "stream": true, "stream_options": {"include_usage": true},
                    "temperature": 0.0, "reasoning_effort": if low { "low" } else { "off" }
                });
                if !low {
                    expected["chat_template_kwargs"] = json!({"enable_thinking": false});
                }
                assert_eq!(data, expected);
            }
        }
        Ok(())
    }

    #[test]
    fn q53_model_override_preserves_request_and_omits_key() -> Result<()> {
        let client = Client::builder().no_proxy().build()?;
        let endpoint = Endpoint::parse("qwen-omlx")?;
        let model = "Qwen4-35B-A3B-4bit-text";
        let jobs = crate::plan("q53")?;
        for job in jobs {
            let request = endpoint
                .request(&client, 19090, &job, model, false)?
                .build()?;
            let body: Value = serde_json::from_slice(request.body().unwrap().as_bytes().unwrap())?;
            assert_eq!(body["model"], model);
            assert_eq!(body["messages"], json!([{"role":"user","content":job.1}]));
            assert_eq!(body["max_tokens"], job.2);
            assert!(body.get("expected").is_none());
            assert!(!request.headers().contains_key("Authorization"));
            assert_eq!(request.url().host_str(), Some("127.0.0.1"));
        }
        assert!(Endpoint::Strata("off").accepts_model("qwen4-35b-a3b-gsq-rco-q3_k_xxs"));
        for id in [
            "",
            "http://outside",
            "/absolute/path",
            r"id\path",
            "key\nvalue",
            "-id",
        ] {
            assert!(!endpoint.accepts_model(id));
        }
        Ok(())
    }

    #[test]
    fn local_requests_use_fixed_aliases_without_credentials() -> Result<()> {
        let client = Client::builder().no_proxy().build()?;
        for mode in [
            "low",
            "qwen-llama",
            "qwen-llama-low",
            "qwen-omlx",
            "qwen-omlx-low",
            "muse-omlx-low",
        ] {
            let endpoint = Endpoint::parse(mode)?;
            let req = endpoint
                .request(
                    &client,
                    18087,
                    &("id".into(), "uma pergunta".into(), 128),
                    endpoint.model(),
                    false,
                )?
                .build()?;
            assert_eq!(
                req.url().as_str(),
                "http://127.0.0.1:18087/v1/chat/completions"
            );
            assert!(!req.headers().contains_key("Authorization"));
            let data: Value = serde_json::from_slice(req.body().unwrap().as_bytes().unwrap())?;
            assert_eq!(data["seed"], 42);
            assert_eq!(data["temperature"], 0.0);
            assert_eq!(data["max_tokens"], 128);
            assert_eq!(
                data["messages"],
                json!([{"role":"user","content":"uma pergunta"}])
            );
            if mode == "low" {
                assert_eq!(data["model"], "muse");
                assert_eq!(data["reasoning_effort"], "low");
                assert!(data["chat_template_kwargs"].is_null());
            } else {
                let low = mode.ends_with("-low");
                let kwargs = &data["chat_template_kwargs"];
                assert_eq!(kwargs["enable_thinking"], low);
                assert_eq!(kwargs["reasoning_effort"], if low { "low" } else { "off" });
            }
            if mode.contains("-omlx") {
                assert!(!endpoint.llama());
                assert_eq!(req.headers()["X-oMLX-Cache"], "off");
                assert_eq!(
                    data["model"],
                    if mode.starts_with("muse") {
                        "Muse-Glimmer-1.5-30B"
                    } else {
                        "Qwen4-35B-A3B-3bit-text"
                    }
                );
            } else {
                assert!(endpoint.llama());
                assert_eq!(data["cache_prompt"], false);
                if mode.starts_with("qwen") {
                    assert_eq!(data["model"], "qwen");
                }
            }
        }
        assert_eq!(Endpoint::parse("qwen")?, Endpoint::Strata("off"));
        assert_eq!(Endpoint::parse("qwen-low")?, Endpoint::Strata("low"));
        Ok(())
    }
}
