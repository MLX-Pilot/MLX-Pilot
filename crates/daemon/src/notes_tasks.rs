//! Local notes, task controls and reminder notifications.
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::response::Sse;
use axum::Json;
use chrono::Utc;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::broadcast;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::{Stream, StreamExt};

use crate::jobs::{self, open_sqlite, sql_error};

/// A single checklist item inside a note.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChecklistItem {
    pub text: String,
    #[serde(default)]
    pub done: bool,
}

/// A note record as stored in SQLite.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteRecord {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub due_date: Option<String>,
    #[serde(default)]
    pub checklist: Vec<ChecklistItem>,
    pub created_at: String,
    pub updated_at: String,
}

/// Request body for creating or updating a note.
#[derive(Debug, Clone, Deserialize)]
pub struct NoteRequest {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub due_date: Option<String>,
    #[serde(default)]
    pub checklist: Vec<ChecklistItem>,
}

// ── Toast notification ─────────────────────────────────────────────────────

/// A toast event delivered to the UI via SSE.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToastEvent {
    pub task_id: Option<String>,
    pub title: String,
    pub message: String,
    /// `info`, `success`, `error`, `warning`
    pub kind: String,
    pub timestamp: String,
}

struct ToastChannel {
    tx: broadcast::Sender<ToastEvent>,
    first: std::sync::Mutex<Option<broadcast::Receiver<ToastEvent>>>,
}

impl ToastChannel {
    fn new() -> Self {
        // Keep startup reminders in the bounded channel until the UI opens its first SSE stream.
        let (tx, rx) = broadcast::channel(64);
        Self {
            tx,
            first: std::sync::Mutex::new(Some(rx)),
        }
    }

    fn subscribe(&self) -> broadcast::Receiver<ToastEvent> {
        self.first
            .lock()
            .unwrap()
            .take()
            .unwrap_or_else(|| self.tx.subscribe())
    }
}

fn toast_channel() -> &'static ToastChannel {
    static CHANNEL: std::sync::OnceLock<ToastChannel> = std::sync::OnceLock::new();
    CHANNEL.get_or_init(ToastChannel::new)
}

/// Push a toast event onto the broadcast channel (fire-and-forget).
pub fn push_toast(task_id: Option<String>, title: &str, message: &str, kind: &str) {
    let event = ToastEvent {
        task_id,
        title: title.to_string(),
        message: message.to_string(),
        kind: kind.to_string(),
        timestamp: Utc::now().to_rfc3339(),
    };
    let _ = toast_channel().tx.send(event);
}

fn row_to_note(row: &rusqlite::Row) -> rusqlite::Result<NoteRecord> {
    let checklist_json: String = row.get(6)?;
    let checklist = serde_json::from_str(&checklist_json).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(6, rusqlite::types::Type::Text, Box::new(e))
    })?;
    Ok(NoteRecord {
        id: row.get(0)?,
        title: row.get(1)?,
        content: row.get(2)?,
        color: row.get(3)?,
        pinned: row.get(4)?,
        due_date: row.get(5)?,
        checklist,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

// ── Note CRUD stores ────────────────────────────────────────────────────────

pub async fn list_notes(db_path: &Path) -> io::Result<Vec<NoteRecord>> {
    let db_path = db_path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let conn = open_sqlite(&db_path)?;
        let mut stmt = conn
            .prepare(
                "SELECT id, title, content, color, pinned, due_date,
                        checklist_json, created_at, updated_at
                 FROM notes
                 ORDER BY pinned DESC, updated_at DESC",
            )
            .map_err(sql_error)?;
        let rows = stmt.query_map([], row_to_note).map_err(sql_error)?;
        let mut notes = Vec::new();
        for row in rows {
            notes.push(row.map_err(sql_error)?);
        }
        Ok(notes)
    })
    .await
    .map_err(|e| io::Error::other(e.to_string()))?
}

async fn create_note(db_path: &Path, req: &NoteRequest) -> io::Result<NoteRecord> {
    let db_path = db_path.to_path_buf();
    let req = req.clone();
    tokio::task::spawn_blocking(move || {
        let conn = open_sqlite(&db_path)?;
        let now = Utc::now().to_rfc3339();
        let id = uuid::Uuid::new_v4().to_string();
        let checklist = serde_json::to_string(&req.checklist)?;
        conn.query_row(
            "INSERT INTO notes (id,title,content,color,pinned,due_date,
            checklist_json,created_at,updated_at)
            VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?8)
            RETURNING id,title,content,color,pinned,due_date,checklist_json,created_at,updated_at",
            params![
                id,
                req.title,
                req.content,
                req.color,
                req.pinned,
                req.due_date,
                checklist,
                now
            ],
            row_to_note,
        )
        .map_err(sql_error)
    })
    .await
    .map_err(io::Error::other)?
}

async fn update_note(
    db_path: &Path,
    id: &str,
    req: &NoteRequest,
) -> io::Result<Option<NoteRecord>> {
    let db_path = db_path.to_path_buf();
    let id = id.to_string();
    let req = req.clone();
    tokio::task::spawn_blocking(move || {
        let conn = open_sqlite(&db_path)?;
        let checklist = serde_json::to_string(&req.checklist)?;
        conn.query_row(
            "UPDATE notes SET title=?2,content=?3,color=?4,pinned=?5,
            due_date=?6,checklist_json=?7,updated_at=?8 WHERE id=?1
            RETURNING id,title,content,color,pinned,due_date,checklist_json,created_at,updated_at",
            params![
                id,
                req.title,
                req.content,
                req.color,
                req.pinned,
                req.due_date,
                checklist,
                Utc::now().to_rfc3339()
            ],
            row_to_note,
        )
        .optional()
        .map_err(sql_error)
    })
    .await
    .map_err(io::Error::other)?
}

pub async fn delete_note(db_path: &Path, id: &str) -> io::Result<bool> {
    let db_path = db_path.to_path_buf();
    let id = id.to_string();
    tokio::task::spawn_blocking(move || {
        let conn = open_sqlite(&db_path)?;
        let changed = conn
            .execute("DELETE FROM notes WHERE id = ?1", params![id])
            .map_err(sql_error)?;
        Ok(changed > 0)
    })
    .await
    .map_err(|e| io::Error::other(e.to_string()))?
}

// ── Note API handlers ───────────────────────────────────────────────────────

pub async fn notes_list(
    State(state): State<crate::AppState>,
) -> Result<Json<Vec<NoteRecord>>, StatusCode> {
    list_notes(&state.state_db_path)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

pub async fn notes_create(
    State(state): State<crate::AppState>,
    Json(req): Json<NoteRequest>,
) -> Result<Json<NoteRecord>, StatusCode> {
    create_note(&state.state_db_path, &req)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

pub async fn notes_update(
    State(state): State<crate::AppState>,
    AxumPath(note_id): AxumPath<String>,
    Json(req): Json<NoteRequest>,
) -> Result<Json<NoteRecord>, StatusCode> {
    update_note(&state.state_db_path, &note_id, &req)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

pub async fn notes_delete(
    State(state): State<crate::AppState>,
    AxumPath(note_id): AxumPath<String>,
) -> Result<Json<Value>, StatusCode> {
    let ok = delete_note(&state.state_db_path, &note_id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if ok {
        Ok(Json(serde_json::json!({"ok": true})))
    } else {
        Err(StatusCode::NOT_FOUND)
    }
}

// ── Task lifecycle API handlers ─────────────────────────────────────────────

async fn set_paused(
    db_path: &Path,
    task_id: String,
    paused: bool,
) -> Result<Json<Value>, StatusCode> {
    let db_path = db_path.to_path_buf();
    let changed = tokio::task::spawn_blocking(move || {
        let conn = open_sqlite(&db_path)?;
        conn.execute(
            "UPDATE scheduled_tasks SET paused=?1 WHERE id=?2",
            params![paused, task_id],
        )
        .map_err(sql_error)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if changed == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(Json(serde_json::json!({"ok":true,"paused":paused})))
}

pub async fn task_pause(
    State(state): State<crate::AppState>,
    AxumPath(task_id): AxumPath<String>,
) -> Result<Json<Value>, StatusCode> {
    set_paused(&state.state_db_path, task_id, true).await
}

pub async fn task_resume(
    State(state): State<crate::AppState>,
    AxumPath(task_id): AxumPath<String>,
) -> Result<Json<Value>, StatusCode> {
    set_paused(&state.state_db_path, task_id, false).await
}

/// Request body for run-now.
#[derive(Debug, Deserialize)]
pub struct RunNowRequest {
    /// Optional override payload.
    #[serde(default)]
    pub payload_json: Option<String>,
}

/// Execute a scheduled task immediately ("run now").
pub async fn task_run_now(
    State(state): State<crate::AppState>,
    AxumPath(task_id): AxumPath<String>,
    Json(req): Json<RunNowRequest>,
) -> Result<Json<Value>, StatusCode> {
    let db_path = state.state_db_path.clone();
    let id = task_id.clone();
    let mut task = tokio::task::spawn_blocking(move || {
        let conn = open_sqlite(&db_path)?;
        conn.query_row(
            "SELECT id,name,schedule_kind,cron_expr,interval_secs,run_at,job_kind,payload_json,
                enabled,created_at,last_run_at,action_type,action_config,paused
             FROM scheduled_tasks WHERE id=?1",
            params![id],
            jobs::row_to_scheduled_task,
        )
        .optional()
        .map_err(sql_error)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;
    if let Some(raw) = req.payload_json {
        serde_json::from_str::<Value>(&raw).map_err(|_| StatusCode::BAD_REQUEST)?;
        task.payload_json = Some(raw);
    }
    let job_id = jobs::spawn_task(
        &state.jobs,
        state.task_dispatcher.clone(),
        state.state_db_path.clone(),
        task,
        None,
        Arc::new(jobs::RealClock),
    )
    .await;
    let status = state.jobs.get(&job_id).await.map(|job| job.status);
    Ok(Json(
        serde_json::json!({"ok":true, "task_id":task_id, "job_id":job_id,"status":status}),
    ))
}

// ── Toast SSE endpoint ──────────────────────────────────────────────────────

/// SSE stream of toast events for the UI.
pub async fn toast_stream(
) -> Result<Sse<impl Stream<Item = Result<axum::response::sse::Event, io::Error>>>, StatusCode> {
    let rx = toast_channel().subscribe();
    let stream = BroadcastStream::new(rx).map(|result| match result {
        Ok(event) => {
            let json = serde_json::to_string(&event).unwrap_or_default();
            Ok(axum::response::sse::Event::default().data(json))
        }
        Err(_) => {
            Ok(axum::response::sse::Event::default().comment("some notifications were skipped"))
        }
    });
    Ok(Sse::new(stream).keep_alive(
        axum::response::sse::KeepAlive::new()
            .interval(Duration::from_secs(30))
            .text("keep-alive"),
    ))
}

// ── Task history endpoint ──────────────────────────────────────────────────

pub async fn task_history(
    State(state): State<crate::AppState>,
    AxumPath(task_id): AxumPath<String>,
) -> Result<Json<Value>, StatusCode> {
    let runs = jobs::list_task_runs(&state.state_db_path, &task_id, 100)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({
        "task_id": task_id,
        "runs": runs,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn setup_test_db() -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("agent/state.sqlite");
        mlx_agent_core::SessionStore::new(dir.path().join("sessions"))
            .await
            .unwrap();
        (dir, path)
    }

    #[tokio::test]
    async fn notes_crud_roundtrip() {
        let (_dir, db_path) = setup_test_db().await;
        // Create.
        let note = create_note(
            &db_path,
            &NoteRequest {
                title: "Test Note".into(),
                content: "Hello world".into(),
                color: Some("#ff0000".into()),
                pinned: true,
                due_date: Some("2025-12-25".into()),
                checklist: vec![ChecklistItem {
                    text: "do thing".into(),
                    done: false,
                }],
            },
        )
        .await
        .unwrap();
        assert_eq!(note.title, "Test Note");
        assert!(note.pinned);

        // List.
        let notes = list_notes(&db_path).await.unwrap();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].id, note.id);

        // Update.
        let updated = update_note(
            &db_path,
            &note.id,
            &NoteRequest {
                title: "Updated Note".into(),
                content: "Updated content".into(),
                color: None,
                pinned: false,
                due_date: None,
                checklist: vec![],
            },
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(updated.title, "Updated Note");
        assert!(!updated.pinned);
        assert_eq!(note.created_at, updated.created_at);

        // Delete.
        let deleted = delete_note(&db_path, &note.id).await.unwrap();
        assert!(deleted);

        let notes = list_notes(&db_path).await.unwrap();
        assert!(notes.is_empty());

        // Delete non-existent.
        let deleted2 = delete_note(&db_path, "nonexistent").await.unwrap();
        assert!(!deleted2);
    }

    #[tokio::test]
    async fn task_pause_resume_roundtrip() {
        let (_dir, db_path) = setup_test_db().await;
        let conn = open_sqlite(&db_path).unwrap();
        conn.execute(
            "INSERT INTO scheduled_tasks (id,name,created_at) VALUES ('t', 'Test', ?1)",
            params![Utc::now().to_rfc3339()],
        )
        .unwrap();
        for paused in [true, false] {
            let response = set_paused(&db_path, "t".into(), paused).await.unwrap();
            assert_eq!(response.0["paused"], paused);
            assert_eq!(
                jobs::list_scheduled_tasks(&db_path).await.unwrap()[0].paused,
                paused
            );
        }
        assert_eq!(
            set_paused(&db_path, "missing".into(), true)
                .await
                .unwrap_err(),
            StatusCode::NOT_FOUND
        );
    }

    #[test]
    fn startup_reminder_reaches_only_the_first_subscriber() {
        let channel = ToastChannel::new();
        channel
            .tx
            .send(ToastEvent {
                task_id: None,
                title: "Reminder".into(),
                message: "Due".into(),
                kind: "success".into(),
                timestamp: Utc::now().to_rfc3339(),
            })
            .unwrap();
        assert_eq!(channel.subscribe().try_recv().unwrap().message, "Due");
        assert!(matches!(
            channel.subscribe().try_recv(),
            Err(broadcast::error::TryRecvError::Empty)
        ));
    }

    #[tokio::test]
    async fn toast_broadcast_multiple_subscribers() {
        let mut listeners = [toast_channel().subscribe(), toast_channel().subscribe()];
        let tag = uuid::Uuid::new_v4().to_string();
        push_toast(Some(tag.clone()), "Reminder", "hello", "success");
        for listener in &mut listeners {
            let event = tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    let event = listener.recv().await.unwrap();
                    if event.task_id.as_deref() == Some(tag.as_str()) {
                        break event;
                    }
                }
            })
            .await
            .unwrap();
            assert_eq!(event.message, "hello");
            assert_eq!(event.kind, "success");
        }
    }

    #[tokio::test]
    async fn note_checklist_serialization_roundtrip() {
        let checklist = vec![
            ChecklistItem {
                text: "Buy milk".into(),
                done: true,
            },
            ChecklistItem {
                text: "Walk dog".into(),
                done: false,
            },
        ];
        let json = serde_json::to_string(&checklist).unwrap();
        let parsed: Vec<ChecklistItem> = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.len(), 2);
        assert!(parsed[0].done);
        assert!(!parsed[1].done);
        assert_eq!(parsed[0].text, "Buy milk");
    }

    #[tokio::test]
    async fn note_with_empty_checklist() {
        let (_dir, db_path) = setup_test_db().await;

        let note = create_note(
            &db_path,
            &NoteRequest {
                title: "Empty checklist".into(),
                content: "".into(),
                color: None,
                pinned: false,
                due_date: None,
                checklist: vec![],
            },
        )
        .await
        .unwrap();

        assert!(note.checklist.is_empty());

        // Verify in DB.
        let notes = list_notes(&db_path).await.unwrap();
        assert_eq!(notes.len(), 1);
        assert!(notes[0].checklist.is_empty());
    }

    #[tokio::test]
    async fn note_color_null_vs_set() {
        let (_dir, db_path) = setup_test_db().await;

        let n1 = create_note(
            &db_path,
            &NoteRequest {
                title: "No color".into(),
                content: "".into(),
                color: None,
                pinned: false,
                due_date: None,
                checklist: vec![],
            },
        )
        .await
        .unwrap();
        assert!(n1.color.is_none());

        let n2 = create_note(
            &db_path,
            &NoteRequest {
                title: "With color".into(),
                content: "".into(),
                color: Some("#39d0d8".into()),
                pinned: false,
                due_date: None,
                checklist: vec![],
            },
        )
        .await
        .unwrap();
        assert_eq!(n2.color.as_deref(), Some("#39d0d8"));
    }
}
