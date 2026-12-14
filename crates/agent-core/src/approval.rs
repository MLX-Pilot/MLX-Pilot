//! `ApprovalService` — user approval flow for dangerous tool calls.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;

/// A request sent to the user for approval.
#[derive(Debug, Clone, Serialize)]
pub struct ApprovalRequest {
    pub id: String,
    pub skill_name: Option<String>,
    pub tool_name: String,
    pub description: String,
    pub params_summary: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    /// Risk classification from the policy engine (`low` | `medium` | `high` | `critical`).
    ///
    /// Carried so `ApprovalMode::RiskBased` can decide without re-running policy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub risk: Option<String>,
}

/// The user's decision on an approval request.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum ApprovalDecision {
    AllowOnce,
    AllowSession,
    AllowAlways { pattern: String },
    Deny,
}

/// Errors from the approval flow.
#[derive(Debug, thiserror::Error)]
pub enum ApprovalError {
    #[error("approval timed out after {0:?}")]
    Timeout(Duration),

    #[error("approval request not found: {id}")]
    NotFound { id: String },

    #[error("approval service unavailable")]
    Unavailable,
}

/// Runtime behavior for approval requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalMode {
    /// Dangerous actions are auto-approved.
    Auto,
    /// Dangerous actions wait for user approval.
    #[default]
    Ask,
    /// Dangerous actions are denied immediately.
    Deny,
    /// Low and medium risk run unattended; high and critical still wait for the user.
    ///
    /// This is the middle ground between `Auto` (which waves through file deletion just
    /// as readily as a directory listing) and `Ask` (which prompts on every build
    /// command). Requests with no risk classification are treated as high.
    RiskBased,
}

impl ApprovalMode {
    /// Whether a request at this risk level can proceed without asking the user.
    fn auto_approves(self, risk: Option<&str>) -> bool {
        match self {
            Self::Auto => true,
            Self::Deny | Self::Ask => false,
            // Sem classificação, assume o pior caso e pergunta.
            Self::RiskBased => matches!(
                risk.map(str::trim).map(str::to_ascii_lowercase).as_deref(),
                Some("low") | Some("medium")
            ),
        }
    }
}

/// Trait for requesting and managing user approvals.
///
/// Concrete implementation will bridge to the Tauri UI via WebSocket
/// in Phase 3/4.
// async-trait generates #[must_use] on future-returning methods.
#[allow(clippy::double_must_use)]
#[async_trait::async_trait]
pub trait ApprovalService: Send + Sync {
    /// Request approval from the user. Blocks until decision or timeout.
    async fn request_approval(
        &self,
        request: ApprovalRequest,
        timeout: Duration,
    ) -> Result<ApprovalDecision, ApprovalError>;

    /// Resolve a pending approval. Called by the API endpoint (`/agent/approve`).
    async fn resolve(&self, id: &str, decision: ApprovalDecision) -> Result<(), ApprovalError>;

    /// Check if a pattern is in the persistent allowlist.
    fn is_allowed(&self, tool_name: &str, params_pattern: &str) -> bool;

    /// Add a pattern to the persistent allowlist.
    fn add_allowlist_entry(&self, tool_name: &str, pattern: String);
}

/// A concrete implementation of `ApprovalService`.
pub struct DefaultApprovalService {
    mode: std::sync::RwLock<ApprovalMode>,
    state: Arc<ApprovalState>,
    events: Option<Arc<crate::events::EventBus>>,
}

#[derive(Default)]
struct ApprovalState {
    // Pending requests waiting for user decision.
    pending: std::sync::Mutex<
        std::collections::HashMap<String, tokio::sync::oneshot::Sender<ApprovalDecision>>,
    >,
    // Persistent allowlist (tool_name -> Vec<pattern>)
    allowlist: std::sync::RwLock<std::collections::HashMap<String, Vec<String>>>,
}

struct PendingApproval<'a> {
    state: &'a ApprovalState,
    id: &'a str,
}

impl Drop for PendingApproval<'_> {
    fn drop(&mut self) {
        if let Ok(mut pending) = self.state.pending.lock() {
            pending.remove(self.id);
        }
    }
}

impl DefaultApprovalService {
    pub fn new() -> Self {
        Self::with_mode(ApprovalMode::Ask)
    }

    pub fn with_mode(mode: ApprovalMode) -> Self {
        Self {
            mode: std::sync::RwLock::new(mode),
            state: Arc::default(),
            events: None,
        }
    }

    /// Give a run its own policy while keeping pending decisions reachable by the UI.
    pub fn for_run(&self, mode: ApprovalMode) -> Self {
        Self {
            mode: std::sync::RwLock::new(mode),
            state: Arc::clone(&self.state),
            events: None,
        }
    }

    pub fn for_run_with_events(
        &self,
        mode: ApprovalMode,
        events: Arc<crate::events::EventBus>,
    ) -> Self {
        let mut service = self.for_run(mode);
        service.events = Some(events);
        service
    }

    pub fn set_mode(&self, mode: ApprovalMode) {
        if let Ok(mut current) = self.mode.write() {
            *current = mode;
        }
    }

    pub fn mode(&self) -> ApprovalMode {
        self.mode.read().map(|m| *m).unwrap_or(ApprovalMode::Ask)
    }
}

impl Default for DefaultApprovalService {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl ApprovalService for DefaultApprovalService {
    async fn request_approval(
        &self,
        request: ApprovalRequest,
        timeout: Duration,
    ) -> Result<ApprovalDecision, ApprovalError> {
        let mode = self.mode();
        if matches!(mode, ApprovalMode::Deny) {
            return Ok(ApprovalDecision::Deny);
        }
        if mode.auto_approves(request.risk.as_deref()) {
            return Ok(ApprovalDecision::AllowOnce);
        }

        let (tx, rx) = tokio::sync::oneshot::channel();

        self.state
            .pending
            .lock()
            .map_err(|_| ApprovalError::Unavailable)?
            .insert(request.id.clone(), tx);
        let _guard = PendingApproval {
            state: &self.state,
            id: &request.id,
        };

        if let Some(events) = &self.events {
            events.emit(crate::events::AgentEvent::ApprovalRequired {
                request: request.clone(),
            });
        }
        let result = match tokio::time::timeout(timeout, rx).await {
            Ok(Ok(decision)) => Ok(decision),
            Ok(Err(_)) => Err(ApprovalError::Unavailable),
            Err(_) => Err(ApprovalError::Timeout(timeout)),
        };
        if let Some(events) = &self.events {
            let decision = match &result {
                Ok(ApprovalDecision::Deny) => "denied",
                Ok(_) => "approved",
                Err(_) => "expired",
            };
            events.emit(crate::events::AgentEvent::ApprovalReceived {
                id: request.id.clone(),
                decision: decision.into(),
            });
        }
        result
    }

    async fn resolve(&self, id: &str, decision: ApprovalDecision) -> Result<(), ApprovalError> {
        let mut pending = self
            .state
            .pending
            .lock()
            .map_err(|_| ApprovalError::Unavailable)?;
        if let Some(sender) = pending.remove(id) {
            let _ = sender.send(decision);
            Ok(())
        } else {
            Err(ApprovalError::NotFound { id: id.to_string() })
        }
    }

    fn is_allowed(&self, tool_name: &str, params_pattern: &str) -> bool {
        if let Ok(allowlist) = self.state.allowlist.read() {
            if let Some(patterns) = allowlist.get(tool_name) {
                return patterns.iter().any(|p| p == params_pattern || p == "*");
            }
        }
        false
    }

    fn add_allowlist_entry(&self, tool_name: &str, pattern: String) {
        if let Ok(mut allowlist) = self.state.allowlist.write() {
            let patterns = allowlist.entry(tool_name.to_string()).or_default();
            if !patterns.contains(&pattern) {
                patterns.push(pattern);
                // TODO: Persist to allowlist.json
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approval_request_serializes() {
        let req = ApprovalRequest {
            id: "test-123".into(),
            skill_name: Some("weather".into()),
            tool_name: "exec".into(),
            description: "Run curl".into(),
            params_summary: "curl wttr.in".into(),
            created_at: Utc::now(),
            expires_at: Utc::now(),

            risk: None,
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("test-123"));
    }

    #[test]
    fn approval_decision_variants() {
        let once = ApprovalDecision::AllowOnce;
        let json = serde_json::to_string(&once).unwrap();
        assert!(json.contains("allow_once"));
    }

    #[tokio::test]
    async fn approval_auto_mode_returns_allow() {
        let service = DefaultApprovalService::with_mode(ApprovalMode::Auto);
        let decision = service
            .request_approval(
                ApprovalRequest {
                    id: "id".into(),
                    skill_name: None,
                    tool_name: "exec".into(),
                    description: "desc".into(),
                    params_summary: "{}".into(),
                    created_at: Utc::now(),
                    expires_at: Utc::now(),

                    risk: None,
                },
                Duration::from_secs(1),
            )
            .await
            .unwrap();

        assert!(matches!(decision, ApprovalDecision::AllowOnce));
    }

    fn request_with_risk(risk: Option<&str>) -> ApprovalRequest {
        ApprovalRequest {
            id: "id".into(),
            skill_name: None,
            tool_name: "exec".into(),
            description: "desc".into(),
            params_summary: "{}".into(),
            created_at: Utc::now(),
            expires_at: Utc::now(),
            risk: risk.map(ToString::to_string),
        }
    }

    #[tokio::test]
    async fn cancelling_a_pending_approval_removes_it() {
        let bus = Arc::new(crate::events::EventBus::default());
        let mut events = bus.subscribe();
        let service =
            Arc::new(DefaultApprovalService::new().for_run_with_events(ApprovalMode::Ask, bus));
        let request = request_with_risk(Some("high"));
        let id = request.id.clone();
        let waiting = tokio::spawn({
            let service = service.clone();
            async move {
                service
                    .request_approval(request, Duration::from_secs(30))
                    .await
            }
        });
        let event = events.recv().await.unwrap();
        assert!(matches!(
            event,
            crate::events::AgentEvent::ApprovalRequired { .. }
        ));
        waiting.abort();
        assert!(waiting.await.unwrap_err().is_cancelled());
        assert!(matches!(
            service.resolve(&id, ApprovalDecision::AllowOnce).await,
            Err(ApprovalError::NotFound { .. })
        ));
    }

    #[tokio::test]
    async fn run_modes_stay_independent_and_pending_decisions_reach_the_ui() {
        let service = DefaultApprovalService::new();
        let asking = service.for_run(ApprovalMode::Ask);
        let denied = service.for_run(ApprovalMode::Deny);
        service.set_mode(ApprovalMode::Auto);
        assert_eq!(asking.mode(), ApprovalMode::Ask);
        assert_eq!(denied.mode(), ApprovalMode::Deny);
        let (answer, reply) = tokio::join!(
            biased;
            asking.request_approval(request_with_risk(None), Duration::from_secs(1)),
            service.resolve("id", ApprovalDecision::AllowOnce),
        );
        assert!(reply.is_ok());
        assert!(matches!(answer, Ok(ApprovalDecision::AllowOnce)));
    }

    #[tokio::test]
    async fn risk_based_mode_auto_approves_low_and_medium() {
        let service = DefaultApprovalService::with_mode(ApprovalMode::RiskBased);

        for risk in ["low", "medium", "LOW", " Medium "] {
            let decision = service
                .request_approval(request_with_risk(Some(risk)), Duration::from_millis(50))
                .await
                .unwrap();
            assert!(
                matches!(decision, ApprovalDecision::AllowOnce),
                "risco {risk} deveria passar sem perguntar"
            );
        }
    }

    #[tokio::test]
    async fn risk_based_mode_still_asks_for_high_risk() {
        let service = DefaultApprovalService::with_mode(ApprovalMode::RiskBased);

        // Ninguém responde, então o pedido precisa expirar em vez de ser liberado.
        for risk in [Some("high"), Some("critical"), None] {
            let result = service
                .request_approval(request_with_risk(risk), Duration::from_millis(50))
                .await;
            assert!(
                matches!(result, Err(ApprovalError::Timeout(_))),
                "risco {risk:?} nao deveria ser auto-aprovado"
            );
        }
    }

    #[tokio::test]
    async fn approval_deny_mode_returns_deny() {
        let service = DefaultApprovalService::with_mode(ApprovalMode::Deny);
        let decision = service
            .request_approval(
                ApprovalRequest {
                    id: "id".into(),
                    skill_name: None,
                    tool_name: "exec".into(),
                    description: "desc".into(),
                    params_summary: "{}".into(),
                    created_at: Utc::now(),
                    expires_at: Utc::now(),

                    risk: None,
                },
                Duration::from_secs(1),
            )
            .await
            .unwrap();

        assert!(matches!(decision, ApprovalDecision::Deny));
    }
}
