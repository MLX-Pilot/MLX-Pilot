//! # mlx-agent-tools
//!
//! Tool trait, core types, and built-in tool implementations for the
//! MLX-Pilot agent. This crate defines the interface that all tools
//! (file I/O, exec, web, etc.) must implement.

pub mod checkpoints;
pub mod sandbox;
pub mod scheduler;
pub mod tool;
pub mod tools;
pub mod types;

// Re-exports for convenience.
pub use checkpoints::{
    list_file_checkpoints, record_file_checkpoint, restore_file_checkpoint, FileCheckpointRecord,
    FileCheckpointRestoreResult, FileCheckpointSummary,
};
pub use scheduler::schedule_exec_task;
pub use tool::Tool;
pub use tools::{
    EditFileTool, ExecTool, GlobTool, GrepTool, ListDirTool, ReadFileTool, WriteFileTool,
};
pub use types::{
    ExecutionDomain, ExecutionMode, ExecutionPriority, ParamSchema, ToolContext, ToolDefinition,
    ToolError, ToolResult,
};

/// Keep the daemon's local credentials out of tool subprocesses and hide Windows consoles.
pub fn prepare_child_process(command: &mut tokio::process::Command) {
    command.env_remove("OMLX_API_KEY");
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
}

#[test]
fn child_process_does_not_inherit_omlx_credentials() {
    let mut command = tokio::process::Command::new("tool");
    prepare_child_process(&mut command);
    assert!(command
        .as_std()
        .get_envs()
        .any(|(key, value)| key == "OMLX_API_KEY" && value.is_none()));
}
