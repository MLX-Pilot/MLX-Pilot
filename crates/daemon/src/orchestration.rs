//! Bounded agent telemetry. Only lifecycle events and catalogued tool names reach the
//! monitor. Prompts, responses, private reasoning and tool arguments never enter its log.

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::Json;
use chrono::{DateTime, Utc};
use mlx_agent_core::{AgentEvent, ContextBudgetTelemetry, EventBus};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, VecDeque};
use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{broadcast, Notify, RwLock};
use tokio_stream::{wrappers::BroadcastStream, Stream, StreamExt};
use tokio_util::sync::CancellationToken;

const MAX_EVENTS: usize = 1000;
const MAX_RECENT: usize = 60;
const MAX_HISTORY: usize = 200;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Status {
    Running,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Action {
    Started,
    Processing,
    Thinking,
    Answering,
    ToolCall,
    ToolResult,
    ToolDenied,
    Delegated,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Activity {
    seq: u64,
    ts: DateTime<Utc>,
    kind: Action,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Metrics {
    tokens_total: usize,
    tool_calls: usize,
    agents: usize,
    elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Summary {
    run_id: String,
    label: String,
    status: Status,
    started_at: DateTime<Utc>,
    ended_at: Option<DateTime<Utc>>,
    metrics: Metrics,
    #[serde(default)]
    can_cancel: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Phase {
    name: String,
    agents: Vec<Summary>,
    progress: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    #[serde(flatten)]
    summary: Summary,
    phases: Vec<Phase>,
    events: VecDeque<Activity>,
    last_seq: u64,
}

#[derive(Default, Serialize)]
pub struct GlobalMetrics {
    active_runs: usize,
    total_runs: usize,
    total_tokens: usize,
    total_tool_calls: usize,
    active_elapsed_ms: u64,
}

#[derive(Serialize)]
pub struct RunList {
    runs: Vec<Summary>,
    metrics: GlobalMetrics,
}

fn model_label(model: &str) -> String {
    let label = model.rsplit("::").next().unwrap_or("").trim();
    if !label.is_empty()
        && label.len() <= 96
        && !label.contains("//")
        && !label.starts_with('/')
        && !label.to_ascii_lowercase().contains("bearer ")
        && !["sk-", "ghp_", "github_pat_", "xoxb-", "eyJ", "AIza", "AKIA"]
            .iter()
            .any(|s| label.contains(s))
        && label
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-:/ ".contains(&c))
    {
        label.to_owned()
    } else {
        "Agent".to_owned()
    }
}

struct Run {
    session: String,
    main: Summary,
    delegates: Vec<Summary>,
    events: VecDeque<Activity>,
    tx: broadcast::Sender<Activity>,
    cancel: Option<CancellationToken>,
    outcome: Option<Status>,
    dirty: bool,
}

impl Run {
    fn new(session: &str, id: String, cancel: Option<CancellationToken>) -> Self {
        let (tx, _) = broadcast::channel(128);
        Self {
            session: session.to_owned(),
            main: Summary {
                run_id: id,
                label: "Agent".into(),
                status: Status::Running,
                started_at: Utc::now(),
                ended_at: None,
                metrics: Metrics {
                    agents: 1,
                    ..Default::default()
                },
                can_cancel: cancel.is_some(),
            },
            delegates: vec![],
            events: VecDeque::new(),
            tx,
            cancel,
            outcome: None,
            dirty: false,
        }
    }

    fn record(&mut self, kind: Action, tool: Option<String>) {
        if matches!(
            kind,
            Action::Thinking | Action::Answering | Action::Processing
        ) && self.events.back().is_some_and(|last| last.kind == kind)
        {
            return;
        }
        let event = Activity {
            seq: self.events.back().map_or(1, |last| last.seq + 1),
            ts: Utc::now(),
            kind,
            tool,
        };
        if self.events.len() >= MAX_EVENTS {
            self.events.pop_front();
        }
        let _ = self.tx.send(event.clone());
        self.events.push_back(event);
    }

    fn finish(&mut self, status: Status) {
        self.record(
            match status {
                Status::Completed => Action::Completed,
                Status::Failed => Action::Failed,
                Status::Cancelled => Action::Cancelled,
                Status::Running => return,
            },
            None,
        );
        self.main.status = status;
        self.main.ended_at = Some(Utc::now());
        self.main.can_cancel = false;
        self.cancel = None;
        self.dirty = true;
    }

    fn root(&self) -> Summary {
        let mut main = self.main.clone();
        main.metrics.elapsed_ms = millis(main.started_at, main.ended_at);
        main
    }

    fn summary(&self) -> Summary {
        let mut summary = self.root();
        for child in &self.delegates {
            summary.metrics.agents += 1;
            summary.metrics.tokens_total += child.metrics.tokens_total;
            summary.metrics.tool_calls += child.metrics.tool_calls;
        }
        summary
    }

    fn snapshot(&self) -> Snapshot {
        let mut phases = vec![Phase {
            name: "main".into(),
            agents: vec![self.root()],
            progress: if self.main.status == Status::Running {
                0.0
            } else {
                1.0
            },
        }];
        if !self.delegates.is_empty() {
            phases.push(Phase {
                name: "delegation".into(),
                agents: self.delegates.clone(),
                progress: 1.0,
            });
        }
        Snapshot {
            summary: self.summary(),
            phases,
            events: self.events.clone(),
            last_seq: self.events.back().map_or(0, |ev| ev.seq),
        }
    }
}

fn millis(start: DateTime<Utc>, end: Option<DateTime<Utc>>) -> u64 {
    (end.unwrap_or_else(Utc::now) - start)
        .num_milliseconds()
        .max(0) as u64
}

pub struct OrchestrationRegistry {
    runs: RwLock<VecDeque<Run>>,
    tracker: Arc<RwLock<BTreeMap<String, ContextBudgetTelemetry>>>,
    db: PathBuf,
    refresh: Notify,
}

impl OrchestrationRegistry {
    pub fn new(
        tracker: Arc<RwLock<BTreeMap<String, ContextBudgetTelemetry>>>,
        db: PathBuf,
    ) -> Arc<Self> {
        Arc::new(Self {
            runs: RwLock::default(),
            tracker,
            db,
            refresh: Notify::new(),
        })
    }

    pub fn start_consumer(self: &Arc<Self>, bus: &EventBus) {
        let mut rx = bus.subscribe();
        let registry = self.clone();
        tokio::spawn(async move {
            loop {
                // Drain events already emitted by the agent before finalizing its stream.
                tokio::select! {
                    biased;
                    event = rx.recv() => match event {
                        Ok(event) => registry.handle(event).await,
                        Err(broadcast::error::RecvError::Lagged(count)) =>
                            tracing::debug!(count, "Monitor missed events"),
                        Err(broadcast::error::RecvError::Closed) => break,
                    },
                    _ = registry.refresh.notified() => registry.flush().await,
                }
            }
            registry.flush().await;
        });
    }

    pub fn budget_updated(&self) {
        self.refresh.notify_one();
    }

    pub async fn watch_stream(&self, session: &str, id: &str) -> CancellationToken {
        let token = CancellationToken::new();
        self.runs
            .write()
            .await
            .push_front(Run::new(session, id.to_owned(), Some(token.clone())));
        token
    }

    pub async fn finish_stream(&self, session: &str, id: &str, ok: Option<bool>) {
        let mut runs = self.runs.write().await;
        if let Some(run) = runs
            .iter_mut()
            .find(|r| r.session == session && r.main.run_id == id)
        {
            run.outcome = Some(match ok {
                Some(true) => Status::Completed,
                Some(false) => Status::Failed,
                None => Status::Cancelled,
            });
            self.refresh.notify_one();
        }
    }

    async fn handle(&self, event: AgentEvent) {
        use AgentEvent::*;
        let (session, action, tool) = match &event {
            RunStarted { session_id, .. } => (session_id, Action::Started, None),
            ThinkingDelta { session_id, .. } => (session_id, Action::Thinking, None),
            TextDelta { session_id, .. } => (session_id, Action::Answering, None),
            ActivityDelta { session_id, .. } => (session_id, Action::Processing, None),
            ToolCallStarted {
                session_id, tool, ..
            } => (session_id, Action::ToolCall, Some(tool)),
            ToolCallCompleted {
                session_id, tool, ..
            } => (session_id, Action::ToolResult, Some(tool)),
            ToolCallDenied {
                session_id, tool, ..
            } => (session_id, Action::ToolDenied, Some(tool)),
            SessionHandoff {
                parent_session_id, ..
            } => (parent_session_id, Action::Delegated, None),
            RunCompleted { session_id, .. } => (session_id, Action::Completed, None),
            RunFailed { session_id, .. } => (session_id, Action::Failed, None),
            _ => return,
        };
        let mut runs = self.runs.write().await;
        let mut child = None;
        if let SessionHandoff {
            child_session_id, ..
        } = &event
        {
            if child_session_id != session {
                if let Some(index) = runs.iter().position(|r| &r.session == child_session_id) {
                    if let Some(mut delegate) = runs.remove(index) {
                        // Hand-off follows the child's response and its budget update.
                        if let Some(budget) = self.tracker.read().await.get(child_session_id) {
                            delegate.main.metrics.tokens_total = budget.prompt_tokens_estimate;
                        }
                        child = Some(delegate.summary());
                    }
                }
            }
        }
        // A slow consumer may first see a tool call or a completion.
        let run = match runs
            .iter()
            .position(|r| &r.session == session && r.main.status == Status::Running)
        {
            Some(index) => &mut runs[index],
            None => {
                runs.push_front(Run::new(session, uuid::Uuid::new_v4().to_string(), None));
                runs.front_mut().unwrap()
            }
        };
        if let RunStarted { model, .. } = &event {
            run.main.label = model_label(model);
        }
        if let Some(child) = child {
            run.delegates.push(child);
        }
        if action == Action::ToolCall {
            run.main.metrics.tool_calls += 1;
        }
        if matches!(action, Action::Completed | Action::Failed) {
            // A streaming request may retry on a fallback provider.
            if run.cancel.is_none() {
                run.finish(if action == Action::Completed {
                    Status::Completed
                } else {
                    Status::Failed
                });
                self.refresh.notify_one();
            }
        } else {
            let name = tool
                .and_then(|t| mlx_agent_core::catalog_entry(t))
                .map(|entry| entry.name);
            run.record(action, name);
        }
    }

    async fn flush(&self) {
        let mut updates = vec![];
        {
            let mut runs = self.runs.write().await;
            let tracker = self.tracker.read().await;
            for run in runs.iter_mut() {
                if let Some(status) = run.outcome.take() {
                    run.finish(status);
                }
                if let Some(budget) = tracker.get(&run.session) {
                    let estimate = budget.prompt_tokens_estimate;
                    if budget.last_updated <= run.main.ended_at.unwrap_or_else(Utc::now)
                        && budget.last_updated >= run.main.started_at
                        && estimate != run.main.metrics.tokens_total
                    {
                        run.main.metrics.tokens_total = estimate;
                        run.dirty = run.main.status != Status::Running;
                    }
                }
                if run.dirty {
                    run.dirty = false;
                    updates.push((
                        format!("{:x}", Sha256::digest(run.session.as_bytes())),
                        run.snapshot(),
                    ));
                }
            }
            while runs.len() > MAX_RECENT {
                let Some(index) = runs.iter().rposition(|r| r.main.status != Status::Running)
                else {
                    break;
                };
                runs.remove(index);
            }
        }
        if !updates.is_empty() {
            let path = self.db.clone();
            let saved = tokio::task::spawn_blocking(move || save(path, updates)).await;
            if !matches!(saved, Ok(Ok(()))) {
                tracing::warn!("Could not save monitor history");
            }
        }
    }

    async fn list(&self, limit: usize) -> RunList {
        let path = self.db.clone();
        let history = tokio::task::spawn_blocking(move || history(path)).await;
        let current = self.runs.read().await;
        let mut runs: Vec<Summary> = current.iter().map(Run::summary).collect();
        if let Ok(Ok(saved)) = history {
            for summary in saved {
                if !current.iter().any(|r| {
                    r.main.run_id == summary.run_id
                        || r.delegates.iter().any(|d| d.run_id == summary.run_id)
                }) {
                    runs.push(summary);
                }
            }
        }
        runs.sort_by_key(|r| (r.status != Status::Running, std::cmp::Reverse(r.started_at)));
        let mut metrics = GlobalMetrics {
            total_runs: runs.len(),
            ..Default::default()
        };
        for run in &runs {
            metrics.total_tokens += run.metrics.tokens_total;
            metrics.total_tool_calls += run.metrics.tool_calls;
            if run.status == Status::Running {
                metrics.active_runs += 1;
                metrics.active_elapsed_ms = metrics.active_elapsed_ms.max(run.metrics.elapsed_ms);
            }
        }
        runs.truncate(limit);
        RunList { runs, metrics }
    }

    async fn snapshot(&self, id: String) -> Option<Snapshot> {
        if let Some(run) = self.runs.read().await.iter().find(|r| r.main.run_id == id) {
            return Some(run.snapshot());
        }
        let path = self.db.clone();
        let json = tokio::task::spawn_blocking(move || {
            Connection::open(path)?.query_row(
                "SELECT snapshot_json FROM orchestration_runs WHERE run_id=?1 AND length(root_session_id)=64",
                [id], |row| row.get::<_, String>(0),
            ).optional()
        }).await.ok()?.ok()??;
        serde_json::from_str(&json).ok()
    }

    async fn cancel(&self, id: &str) -> Result<(), StatusCode> {
        let runs = self.runs.read().await;
        let run = runs
            .iter()
            .find(|run| run.main.run_id == id)
            .ok_or(StatusCode::NOT_FOUND)?;
        let token = run
            .cancel
            .as_ref()
            .filter(|_| run.outcome.is_none())
            .ok_or(StatusCode::CONFLICT)?;
        token.cancel();
        Ok(())
    }
}

fn save(path: PathBuf, updates: Vec<(String, Snapshot)>) -> anyhow::Result<()> {
    let mut db = Connection::open(path)?;
    let tx = db.transaction()?;
    for (session, snapshot) in updates {
        let run = &snapshot.summary;
        let status = serde_json::to_value(run.status)?;
        tx.execute(
            "INSERT OR REPLACE INTO orchestration_runs
             (run_id, root_session_id, label, status, started_at, ended_at,
              total_tokens, tool_calls, agents, snapshot_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                run.run_id,
                session,
                run.label,
                status.as_str(),
                run.started_at.to_rfc3339(),
                run.ended_at.map(|t| t.to_rfc3339()),
                run.metrics.tokens_total as i64,
                run.metrics.tool_calls as i64,
                run.metrics.agents as i64,
                serde_json::to_string(&snapshot)?,
                Utc::now().to_rfc3339()
            ],
        )?;
        for phase in snapshot.phases.iter().skip(1) {
            for child in &phase.agents {
                tx.execute(
                    "DELETE FROM orchestration_runs WHERE run_id=?1",
                    [&child.run_id],
                )?;
            }
        }
    }
    tx.execute(
        "DELETE FROM orchestration_runs WHERE run_id IN
         (SELECT run_id FROM orchestration_runs ORDER BY started_at DESC LIMIT -1 OFFSET ?1)",
        [MAX_HISTORY as i64],
    )?;
    tx.commit()?;
    Ok(())
}

fn history(path: PathBuf) -> rusqlite::Result<Vec<Summary>> {
    let db = Connection::open(path)?;
    let mut query = db.prepare(
        "SELECT json_remove(snapshot_json, '$.events', '$.phases')
         FROM orchestration_runs WHERE length(root_session_id)=64
         ORDER BY started_at DESC LIMIT ?1",
    )?;
    let rows = query.query_map([MAX_HISTORY as i64], |row| row.get::<_, String>(0))?;
    let mut runs = vec![];
    for row in rows {
        if let Ok(summary) = serde_json::from_str(&row?) {
            runs.push(summary);
        }
    }
    Ok(runs)
}

#[derive(Deserialize)]
pub struct ListQuery {
    limit: Option<usize>,
}

#[derive(Deserialize)]
pub struct StreamQuery {
    after: Option<u64>,
}

pub async fn orchestration_list(
    State(state): State<crate::AppState>,
    Query(query): Query<ListQuery>,
) -> Json<RunList> {
    Json(
        state
            .orchestration
            .list(query.limit.unwrap_or(50).clamp(1, MAX_HISTORY))
            .await,
    )
}

pub async fn orchestration_metrics(State(state): State<crate::AppState>) -> Json<GlobalMetrics> {
    Json(state.orchestration.list(0).await.metrics)
}

pub async fn orchestration_snapshot(
    State(state): State<crate::AppState>,
    Path(id): Path<String>,
) -> Result<Json<Snapshot>, StatusCode> {
    state
        .orchestration
        .snapshot(id)
        .await
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

pub async fn orchestration_cancel(
    State(state): State<crate::AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, StatusCode> {
    state.orchestration.cancel(&id).await?;
    Ok(StatusCode::ACCEPTED)
}

fn activity_event(activity: &Activity) -> Event {
    Event::default()
        .id(activity.seq.to_string())
        .event("activity")
        .json_data(activity)
        .expect("activity is serializable")
}

fn resync() -> Event {
    Event::default().event("resync").data("{}")
}

fn replay(run: &Run, after: u64) -> Vec<Event> {
    if run
        .events
        .front()
        .is_some_and(|e| e.seq > after.saturating_add(1))
    {
        return vec![resync()];
    }
    run.events
        .iter()
        .filter(|ev| ev.seq > after)
        .map(activity_event)
        .collect()
}

pub async fn orchestration_stream(
    State(state): State<crate::AppState>,
    Path(id): Path<String>,
    Query(query): Query<StreamQuery>,
    headers: HeaderMap,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, StatusCode> {
    let after = headers
        .get("last-event-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .or(query.after)
        .unwrap_or(0);
    let runs = state.orchestration.runs.read().await;
    let run = runs
        .iter()
        .find(|run| run.main.run_id == id)
        .ok_or(StatusCode::NOT_FOUND)?;
    let backlog = replay(run, after);
    let updates = BroadcastStream::new(run.tx.subscribe()).map(|item| match item {
        Ok(activity) => activity_event(&activity),
        Err(_) => resync(),
    });
    Ok(Sse::new(tokio_stream::iter(backlog).chain(updates).map(Ok))
        .keep_alive(KeepAlive::default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn fixture() -> (tempfile::TempDir, Arc<OrchestrationRegistry>) {
        let folder = tempfile::tempdir().unwrap();
        mlx_agent_core::SessionStore::new(folder.path().join("sessions"))
            .await
            .unwrap();
        let db = folder.path().join("agent/state.sqlite");
        (folder, OrchestrationRegistry::new(Arc::default(), db))
    }

    fn start(session: &str) -> AgentEvent {
        AgentEvent::RunStarted {
            session_id: session.into(),
            model: "strata::Qwen4".into(),
        }
    }

    fn tool(session: &str) -> AgentEvent {
        AgentEvent::ToolCallStarted {
            session_id: session.into(),
            tool: "read_file".into(),
            call_id: "call".into(),
            params: serde_json::json!({"secret":"private-path"}),
        }
    }

    #[tokio::test]
    async fn dropped_start_is_recovered_and_history_never_records_private_content() {
        let (_dir, registry) = fixture().await;
        let session = "secret-session";
        registry.handle(tool(session)).await;
        registry
            .handle(AgentEvent::ThinkingDelta {
                session_id: session.into(),
                delta: "private thoughts".into(),
            })
            .await;
        registry
            .handle(AgentEvent::TextDelta {
                session_id: session.into(),
                delta: "secret answer".into(),
            })
            .await;
        registry
            .handle(AgentEvent::ToolCallCompleted {
                session_id: session.into(),
                tool: "read_file".into(),
                call_id: "call".into(),
                result: "secret".into(),
                result_preview: "private".into(),
            })
            .await;
        registry
            .handle(AgentEvent::RunFailed {
                session_id: session.into(),
                error: "secret-error".into(),
            })
            .await;
        registry.flush().await;
        let restarted = OrchestrationRegistry::new(Arc::default(), registry.db.clone());
        let list = restarted.list(10).await;
        assert_eq!(list.runs.len(), 1);
        assert_eq!(list.metrics.total_tool_calls, 1);
        let snapshot = restarted
            .snapshot(list.runs[0].run_id.clone())
            .await
            .unwrap();
        assert_eq!(snapshot.summary.status, Status::Failed);
        let json = serde_json::to_string(&snapshot).unwrap();
        assert!(json.contains("read_file"));
        assert!(!json.contains("private") && !json.contains("secret"));
        assert_eq!(model_label("https://user:password@host"), "Agent");
    }

    #[tokio::test]
    async fn cancellation_is_scoped_to_a_live_turn_and_does_not_cancel_a_new_turn() {
        let (_dir, registry) = fixture().await;
        let first = registry.watch_stream("s", "one").await;
        registry.handle(start("s")).await;
        registry.cancel("one").await.unwrap();
        assert!(first.is_cancelled());
        registry.finish_stream("s", "one", None).await;
        registry.flush().await;
        let second = registry.watch_stream("s", "two").await;
        registry.handle(start("s")).await;
        assert_eq!(registry.cancel("one").await, Err(StatusCode::CONFLICT));
        assert!(!second.is_cancelled());
        assert_eq!(
            registry
                .snapshot("one".into())
                .await
                .unwrap()
                .summary
                .status,
            Status::Cancelled
        );
        assert_eq!(registry.list(10).await.metrics.active_runs, 1);
    }

    #[tokio::test]
    async fn late_budget_is_saved_and_does_not_carry_to_a_new_turn() {
        use mlx_agent_core::{
            select_model_prompt_profile, ContextBudgetInput, ContextBudgetManager, ToolProfileName,
        };

        let (_dir, registry) = fixture().await;
        registry.handle(start("s")).await;
        let budget = ContextBudgetManager.build(ContextBudgetInput {
            session_id: "s",
            provider_id: "strata",
            model_id: "Qwen4",
            tool_profile: ToolProfileName::Coding,
            execution_mode: mlx_agent_tools::ExecutionMode::ReadOnly,
            profile: &select_model_prompt_profile("strata", "Qwen4"),
            system_prompt_override: None,
            conversation: &[],
            skill_summaries: &[],
            tools: &[],
            aggressive_tool_filtering: false,
        });
        registry
            .handle(AgentEvent::RunCompleted {
                session_id: "s".into(),
                latency_ms: 2,
            })
            .await;
        registry.flush().await;
        assert_eq!(
            history(registry.db.clone()).unwrap()[0]
                .metrics
                .tokens_total,
            0
        );
        assert!(budget.estimated_prompt_tokens > 0);
        registry
            .tracker
            .write()
            .await
            .insert("s".into(), budget.telemetry);
        registry.flush().await;
        assert_eq!(
            history(registry.db.clone()).unwrap()[0]
                .metrics
                .tokens_total,
            budget.estimated_prompt_tokens
        );
        registry.handle(start("s")).await;
        registry.flush().await;
        assert_eq!(registry.list(1).await.runs[0].metrics.tokens_total, 0);
    }

    #[tokio::test]
    async fn delegation_counts_once_including_after_restart() {
        let (_dir, registry) = fixture().await;
        registry.handle(start("parent")).await;
        registry.handle(start("child")).await;
        registry.handle(tool("child")).await;
        registry
            .handle(AgentEvent::RunCompleted {
                session_id: "child".into(),
                latency_ms: 5,
            })
            .await;
        registry.flush().await;
        registry
            .handle(AgentEvent::SessionHandoff {
                parent_session_id: "parent".into(),
                child_session_id: "child".into(),
                handoff_summary: "private".into(),
            })
            .await;
        registry
            .handle(AgentEvent::RunCompleted {
                session_id: "parent".into(),
                latency_ms: 12,
            })
            .await;
        registry.flush().await;
        let runs = history(registry.db.clone()).unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].metrics.agents, 2);
        assert_eq!(runs[0].metrics.tool_calls, 1);
    }

    #[test]
    fn replay_is_bounded_and_deduplicates_streaming_phases() {
        let mut run = Run::new("s", "id".into(), None);
        for _ in 0..500 {
            run.record(Action::Thinking, None);
        }
        assert_eq!(run.events.len(), 1);
        assert!(replay(&run, 1).is_empty());
        for _ in 0..MAX_EVENTS {
            run.record(Action::ToolCall, None);
        }
        assert_eq!(run.events.len(), MAX_EVENTS);
        assert_eq!(replay(&run, 0).len(), 1);
        assert_eq!(replay(&run, 1).len(), MAX_EVENTS);
    }
}
