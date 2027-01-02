//! Lets an AI model change the open model with the tools of the app. Independent of the interface.

mod check;
mod client;
mod conversation;
mod guide;
mod reason;
mod text;
mod tools;

pub use check::check_connection;
pub use client::{Client, Connection, ProviderError, Server, Usage};
pub use conversation::{Conversation, Ending, Limits, Request, Run, Step, run_request};
pub use guide::GUIDE;
pub use reason::Reason;
pub use text::one_line;
pub use tools::{ToolResult, definitions, run_tool};
