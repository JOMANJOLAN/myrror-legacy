//! 工具定义与组装。

pub mod builtin;
pub mod mcp;
pub mod tool;

pub use builtin::builtin_tools;
pub use tool::{Tool, ToolBox, ToolSpec, into_toolbox};
