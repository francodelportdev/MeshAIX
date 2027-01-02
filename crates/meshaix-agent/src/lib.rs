//! Lets an AI model change the open model with the tools of the app. Independent of the interface.

mod activity;
mod arguments;
mod check;
mod client;
mod conversation;
mod guide;
mod memory;
mod reason;
mod stream;
mod text;
mod tools;

pub use activity::{Activity, ActivityKind};
pub use check::check_connection;
pub use client::{Client, Connection, ProviderError, Reasoning, Server, Usage};
pub use conversation::{Conversation, Ending, Event, Limits, Request, Run, Step, run_request};
pub use guide::GUIDE;
pub use memory::Memory;
pub use reason::Reason;
pub use text::one_line;
pub use tools::{ToolResult, definitions, run_tool};
