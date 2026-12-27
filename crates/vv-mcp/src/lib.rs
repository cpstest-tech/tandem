//! Model Context Protocol server for Tandem. The tool logic runs on a
//! `vv_session::Session` owned by a host (headless, or the GUI); the MCP
//! transport only sends it `ToolCall`s through a `McpHandle`.

mod dispatch;
mod edit_tools;
mod extra_tools;
mod host;
mod ids;
mod json;
mod media_tools;
mod server;
mod socket;
mod stdout_guard;
mod tools;

pub use dispatch::{Dispatch, Pending, dispatch};
pub use edit_tools::batch_edit;
pub use host::{
    Disconnected, McpHandle, McpInbox, McpRequest, PendingCalls, Reply, channel, run_headless,
    run_headless_with,
};
pub use ids::media_id as parse_media_id;
pub use ids::timeline_id as parse_timeline_id;
pub use json::{GuiState, project_json, state_json};
pub use media_tools::{encode_png, set_models_dir};
pub use server::{VenturiServer, serve_headless_stdio, serve_headless_stdio_with, serve_stdio};
pub use socket::{SocketServer, bridge_stdio, socket_dir};
pub use stdout_guard::{ProtocolOut, protect_stdout};
pub use tools::*;
