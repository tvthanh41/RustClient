use thiserror::Error;

/// Errors returned by [`crate::ScriptVm`] and Lua 4.0 compatibility normalization.
#[derive(Debug, Error)]
pub enum ScriptError {
    #[error("Lua execution error: {0}")]
    Lua(#[from] mlua::Error),
    #[error("VFS script read error for '{path}': {source}")]
    Vfs {
        path: String,
        #[source]
        source: jx2_vfs::VfsError,
    },
    #[error("Lua instruction budget ({limit}) exceeded")]
    InstructionLimitExceeded { limit: u32 },
    #[error("Lua memory limit ({limit_bytes} bytes) exceeded")]
    MemoryLimitExceeded { limit_bytes: usize },
    #[error("Lua VFS Include nesting depth ({max_depth}) exceeded for '{path}'")]
    IncludeDepthExceeded { path: String, max_depth: usize },
    // U-18-1: Lua 4.0 %upvalue / tag-method scripts are intentionally out of scope.
    #[error("unsupported Lua 4.0 %upvalue syntax at byte offset {offset}")]
    UnsupportedLua4Upvalue { offset: usize },
}
