use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use meshaix_agent::{Client, Connection, Usage, check_connection};
use serde::Serialize;
use tauri::{State, async_runtime};
use tokio::task::AbortHandle;

use crate::connections::{ConnectionList, Connections, Draft};
use crate::failure::{ConnectionErrorCode, Failure};

/// A local model may have to be read from a slow disk first.
const MAX_CHECK_WAIT: Duration = Duration::from_secs(3 * 60);
const MAX_LIST_WAIT: Duration = Duration::from_secs(30);

/// The connections, which wait for each other because the keychain may ask the user.
pub struct ConnectionDesk {
    connections: Arc<Mutex<Connections>>,
    /// The question to a server that is running.
    question: Mutex<Option<AbortHandle>>,
}

/// How many tokens a test used.
#[derive(Serialize)]
pub struct Spent {
    tokens: u64,
}

impl ConnectionDesk {
    pub fn new(connections: Connections) -> Self {
        Self {
            connections: Arc::new(Mutex::new(connections)),
            question: Mutex::new(None),
        }
    }

    async fn ask<T: Send + 'static>(
        &self,
        task: impl FnOnce(&mut Connections) -> Result<T, Failure> + Send + 'static,
    ) -> Result<T, Failure> {
        use_connections(self.connections.clone(), task).await
    }

    /// Prepares the connection in use, with its key.
    pub async fn chosen(&self) -> Result<Connection, Failure> {
        self.ask(|connections| connections.prepare_chosen()).await
    }

    /// Runs a question to a server, in place of the one that was running.
    async fn ask_server<T: Send + 'static>(
        &self,
        question: impl Future<Output = Result<T, Failure>> + Send + 'static,
    ) -> Result<T, Failure> {
        let task = async_runtime::spawn(question);
        self.replace_question(Some(task.inner().abort_handle()));
        task.await.unwrap_or_else(|error| match error {
            tauri::Error::JoinError(error) if error.is_cancelled() => Err(Failure::connection(
                ConnectionErrorCode::CheckCancelled,
                "it was cancelled",
            )),
            _ => Err(Failure::stopped("the part that asks the server")),
        })
    }

    fn replace_question(&self, next: Option<AbortHandle>) {
        let mut question = self.question.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(previous) = std::mem::replace(&mut *question, next) {
            previous.abort();
        }
    }
}

/// Works in another thread, because the keychain can take as long as the user.
async fn use_connections<T: Send + 'static>(
    connections: Arc<Mutex<Connections>>,
    task: impl FnOnce(&mut Connections) -> Result<T, Failure> + Send + 'static,
) -> Result<T, Failure> {
    let work = move || task(&mut connections.lock().unwrap_or_else(PoisonError::into_inner));
    async_runtime::spawn_blocking(work)
        .await
        .unwrap_or_else(|_| Err(Failure::stopped("the part that keeps the connections")))
}

async fn connect(
    connections: Arc<Mutex<Connections>>,
    draft: Draft,
    max_wait: Duration,
) -> Result<Client, Failure> {
    let prepare = move |connections: &mut Connections| connections.prepare(draft);
    let mut connection = use_connections(connections, prepare).await?;
    connection.max_wait = max_wait;
    Ok(Client::new(connection)?)
}

/// Lists the connections, without their keys.
#[tauri::command]
pub async fn list_connections(desk: State<'_, ConnectionDesk>) -> Result<ConnectionList, Failure> {
    desk.ask(|connections| connections.list()).await
}

/// Adds a connection, or changes one. A new key goes to the keychain.
#[tauri::command]
pub async fn save_connection(
    desk: State<'_, ConnectionDesk>,
    draft: Draft,
) -> Result<ConnectionList, Failure> {
    desk.ask(|connections| connections.save(draft)).await
}

/// Picks the connection to use.
#[tauri::command]
pub async fn choose_connection(
    desk: State<'_, ConnectionDesk>,
    id: String,
) -> Result<ConnectionList, Failure> {
    desk.ask(move |connections| connections.choose(&id)).await
}

/// Deletes a connection and its key.
#[tauri::command]
pub async fn delete_connection(
    desk: State<'_, ConnectionDesk>,
    id: String,
) -> Result<ConnectionList, Failure> {
    desk.ask(move |connections| connections.delete(&id)).await
}

/// Deletes the key of a connection, which stays without one.
#[tauri::command]
pub async fn delete_key(
    desk: State<'_, ConnectionDesk>,
    id: String,
) -> Result<ConnectionList, Failure> {
    desk.ask(move |connections| connections.delete_key(&id))
        .await
}

/// Asks the server for the names of its models. It uses no tokens.
#[tauri::command]
pub async fn list_models(
    desk: State<'_, ConnectionDesk>,
    draft: Draft,
) -> Result<Vec<String>, Failure> {
    let connections = desk.connections.clone();
    desk.ask_server(async move {
        let client = connect(connections, draft, MAX_LIST_WAIT).await?;
        Ok(client.list_models().await?)
    })
    .await
}

/// Sends a short message that asks the model to use a tool.
#[tauri::command]
pub async fn test_connection(
    desk: State<'_, ConnectionDesk>,
    draft: Draft,
) -> Result<Spent, Failure> {
    let connections = desk.connections.clone();
    desk.ask_server(async move {
        let client = connect(connections, draft, MAX_CHECK_WAIT).await?;
        Ok(check_connection(&client).await?.into())
    })
    .await
}

/// Stops asking the server, if something is being asked.
#[tauri::command]
pub fn stop_asking(desk: State<'_, ConnectionDesk>) {
    desk.replace_question(None);
}

impl From<Usage> for Spent {
    fn from(usage: Usage) -> Self {
        Self {
            tokens: usage.total(),
        }
    }
}
