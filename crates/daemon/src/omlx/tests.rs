use super::*;
use axum::{
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
    Router,
};
use mlx_ollama_core::{ChatMessage, MessageRole};
use serde_json::{json, Value};
use tokio::net::TcpListener;

#[test]
fn legacy_config_is_off_and_loopback_is_strict() {
    let mut old = serde_json::to_value(AppConfig::default()).unwrap();
    old.as_object_mut().unwrap().remove("omlx_enabled");
    old.as_object_mut().unwrap().remove("omlx_base_url");
    let cfg: AppConfig = serde_json::from_value(old).unwrap();
    assert!(!cfg.omlx_enabled);
    assert!(Service::new(&cfg).client().is_err());
    assert_eq!(cfg.omlx_base_url, default_endpoint());
    assert_eq!(
        endpoint("http://localhost:8000/v1/").unwrap(),
        default_endpoint()
    );
    assert_eq!(
        endpoint("http://[::1]:9000/v1").unwrap(),
        "http://[::1]:9000/v1"
    );
    for bad in [
        "https://localhost:8000/v1",
        "http://127.0.0.1:0/v1",
        "http://127.0.0.1:65536/v1",
        "http://127.0.0.1/v1",
        "http://127.0.0.1:8000/v1/chat",
        "http://127.0.0.1:8000/v1?q=1",
        "http://127.0.0.1:8000/v1#x",
        "http://127.0.0.1:8000@remote:80/v1",
        "http://user@127.0.0.1:80/v1",
        "http://localhost.example:8000/v1",
        "http://192.168.0.1:8000/v1",
        "http://[::]:8000/v1",
        "http://2130706433:8000/v1",
    ] {
        assert_eq!(endpoint(bad), None, "{bad}");
    }
    assert!(crate::chat_input::validate_model_id("omlx:: ").is_err());
    assert!(qualified("omlx::qwen:fast"));
    assert!(qualified("qwen:fast [oMLX]"));
    assert!(!qualified("mlx::omlx-model"));
}

async fn serve(router: Router) -> (Arc<Client>, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    (
        Arc::new(Client::new(url, Some("local-test".into())).unwrap()),
        server,
    )
}

fn request(id: &str) -> ChatRequest {
    ChatRequest {
        model_id: id.into(),
        messages: vec![ChatMessage::text(MessageRole::User, "Olá!")],
        options: Default::default(),
    }
}

async fn catalog(headers: HeaderMap) -> Json<Value> {
    assert_eq!(headers["authorization"], "Bearer local-test");
    Json(json!({"data":[
        {"id":"qwen:fast","owned_by":"omlx","model_type":"llm"},
        {"id":"qwen:fast","owned_by":"omlx","model_type":"llm"},
        {"id":"other","owned_by":"vendor","model_type":"llm"},
        {"id":"embedding","owned_by":"omlx","model_type":"embedding"},
        {"id":"tools","owned_by":"omlx","type":"markitdown"},
        {"id":"audio","owned_by":"omlx","model_type":"audio_tts"},
        {"id":"cloud::ambiguous","owned_by":"omlx"},
        {"id":"","owned_by":"omlx"},
        {"id":"vl","owned_by":"omlx","model_type":"vlm"}
    ]}))
}

async fn completion(headers: HeaderMap, Json(payload): Json<Value>) -> Response {
    assert_eq!(headers["authorization"], "Bearer local-test");
    assert!(!headers.contains_key("x-ignore"));
    assert_eq!(payload["model"], "qwen:fast");
    let call = json!({"index":0,"id":"test-1","type":"function","function":{"name":"demo","arguments":"{}"}});
    let message = if payload["tools"][0]["function"]["name"] == "demo" {
        json!({"tool_calls":[call]})
    } else {
        json!({"reasoning_content":"teste", "content":"Oi!"})
    };
    let usage = json!({"prompt_tokens":5,"completion_tokens":2,"total_tokens":7});
    if payload["stream"] == true {
        assert_eq!(payload["stream_options"]["include_usage"], true);
        let finish = if message.get("tool_calls").is_some() {
            "tool_calls"
        } else {
            "stop"
        };
        let event = json!({"choices":[{"delta":message}]});
        let completed = json!({"choices":[{"delta":{},"finish_reason":finish}]});
        let stats = json!({"choices":[],"usage":usage});
        return (
            [("content-type", "text/event-stream")],
            format!("data: {event}\n\ndata: {completed}\n\ndata: {stats}\n\ndata: [DONE]\n\n"),
        )
            .into_response();
    }
    Json(json!({"choices":[{"message":message}],"usage":usage})).into_response()
}

#[tokio::test]
async fn chat_stream_and_tools_use_visible_alias_without_runtime_overrides() {
    let (client, server) = serve(
        Router::new()
            .route("/v1/models", get(catalog))
            .route("/v1/chat/completions", post(completion)),
    )
    .await;
    let rows = client.list_models().await.unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].id, "omlx::qwen:fast");
    assert_eq!(rows[0].provider, "omlx");
    assert_eq!(rows[1].id, "omlx::vl");
    let available = crate::merge_model_catalogs(Err(unavailable()), rows).unwrap();
    assert_eq!(available[0].id, "omlx::qwen:fast");
    assert!(crate::merge_model_catalogs(Err(unavailable()), vec![]).is_err());
    assert!(matches!(
        client.chat(request("unknown")).await,
        Err(ProviderError::ModelNotFound { .. })
    ));
    let chat = client.chat(request("qwen:fast")).await.unwrap();
    assert_eq!(chat.message.content, "Oi!");
    assert_eq!(chat.provider, "omlx");
    let mut events = client.clone().stream(request("qwen:fast"));
    let mut labels = Vec::new();
    while let Some(event) = events.recv().await {
        if event.event == "done" {
            assert_eq!(event.completion_tokens, Some(2));
            assert!(event.timings.time_to_first_answer_ms.is_some());
        }
        labels.push(event.event);
    }
    assert_eq!(labels, ["status", "thinking_delta", "answer_delta", "done"]);
    let tools: ChatToolsRequest = serde_json::from_value(json!({
        "model_id":"qwen:fast","messages":[{"role":"user","content":"Use demo"}],
        "tools":[{"name":"demo","description":"test","parameters":{"type":"object"}}]
    }))
    .unwrap();
    let runtime = RuntimeProviderConfig {
        base_url: Some("http://127.0.0.1:1/v1".into()),
        api_key: Some("wrong".into()),
        headers: [("x-ignore".into(), "must not leak".into())].into(),
    };
    let tool = client
        .chat_with_tools_with_runtime(tools.clone(), Some(runtime.clone()))
        .await
        .unwrap();
    assert_eq!(tool.message.tool_calls[0].name, "demo");
    let streamed = client
        .chat_with_deltas(tools, Some(runtime), &|_| {})
        .await
        .unwrap();
    assert_eq!(streamed.message.tool_calls[0].name, "demo");
    assert_eq!(streamed.usage.total_tokens, 7);
    server.abort();
}

#[tokio::test]
async fn redirects_and_server_errors_are_not_followed_or_echoed() {
    let (client, server) = serve(
        Router::new()
            .route("/v1/models", get(|| async { Redirect::temporary("/real") }))
            .route("/real", get(catalog)),
    )
    .await;
    assert!(client.model_ids().await.is_err());
    server.abort();
    let (client, server) = serve(Router::new().route("/v1/models", get(catalog)).route(
        "/v1/chat/completions",
        post(|| async { (StatusCode::UNAUTHORIZED, "local-test") }),
    ))
    .await;
    let err = client.chat(request("qwen:fast")).await.unwrap_err();
    assert!(!err.to_string().contains("local-test"));
    server.abort();
}
