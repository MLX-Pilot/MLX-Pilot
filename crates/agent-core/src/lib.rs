//! # mlx-agent-core
//!
//! Core agent infrastructure for the MLX-Pilot: agent loop,
//! tool registry, policy engine, approval service, event bus,
//! audit logging, and session persistence.

pub mod agent_loop;
pub mod agent_runtime;
pub mod approval;
pub mod audit;
pub mod capabilities;
pub mod compare;
pub mod context_budget;
pub mod embeddings;
pub mod events;
pub mod memory;
pub mod memory_manager;
pub mod neural_ocr;
pub mod ooda;
pub mod policy;
pub mod presets;
pub mod prompt_builder;
pub mod registry;
pub mod runtime;
pub mod session;
pub mod session_recall;
pub mod state_store;
pub mod tool_catalog;
pub mod tool_index;

// Re-exports for convenience.
pub use agent_loop::{
    AgentError, AgentLoop, AgentLoopConfig, AgentResponse, DEFAULT_PROVIDER_TIMEOUT,
};
pub use agent_runtime::{
    AgentRuntime, AgentRuntimeConfig, AgentRuntimeResponse, AgentTurnEvent, DelegateTaskRequest,
    GatewayContext, MemoryQuery, MemorySnapshotMode, RuntimeVariant, SessionContextEnvelope,
    StopReason,
};
pub use approval::{
    ApprovalDecision, ApprovalError, ApprovalMode, ApprovalRequest, ApprovalService,
};
pub use audit::{AuditEventType, AuditLog, AuditLogEntry};
pub use capabilities::{
    CapabilityAuthority, CapabilityBinding, CapabilityContextKind, CapabilityError,
    CapabilityManifest, CapabilityScopeRules, CapabilityScopes, CapabilitySubject,
};
pub use compare::{CompareStore, Comparison, ComparisonEntry};
pub use context_budget::{
    ContextBudgetInput, ContextBudgetManager, ContextBudgetOutput, ContextBudgetTelemetry,
    ContextSummaryArtifact, ResponseStyle,
};
pub use events::{AgentEvent, EventBus};
pub use memory::{MemoryPromotionDecision, MemoryRecord, MemorySearchHit, MemoryStore};
pub use memory_manager::{MemoryContextBlock, MemoryLifecycleResult, MemoryManager};
pub use policy::{PolicyConfig, PolicyDecision, PolicyEngine, PolicyToolInspection};
pub use presets::{Preset, PresetStore};
pub use prompt_builder::{
    select_model_prompt_profile, ModelPromptProfile, ModelPromptProfileKind, PromptBuildInput,
    PromptBuildOutput, PromptBuilder, VerbosityLevel,
};
pub use registry::{
    ChannelDescriptor, ChannelRegistry, HelpMetadata, PluginClass, PluginDescriptor,
    PluginRegistry, ToolRegistry,
};
pub use runtime::{LazyRuntimeRegistry, RuntimeHealth, RuntimeStatus, SkillRuntime};
pub use session::{SessionMessage, SessionMeta, SessionSnapshot, SessionStore};
pub use session_recall::{SessionRecall, SessionRecallHit};
pub use tool_catalog::{
    catalog_entry, profile_tool_names, resolve_effective_tool_policy, resolve_tool_access,
    tool_catalog, toolset_profile, toolset_profiles, EffectiveToolPolicy, EffectiveToolPolicyEntry,
    ToolAccessDecision, ToolCatalogEntry, ToolPolicyState, ToolProfileName, ToolRisk, ToolRuleSet,
    ToolRuleTrace, ToolSection, ToolsetDelegationPolicy, ToolsetProfile,
};
